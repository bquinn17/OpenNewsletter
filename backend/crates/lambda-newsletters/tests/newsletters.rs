//! Handler-level tests for `lambda-newsletters` (`docs/design/api.md` §5).

mod common;

use domain::api::NewsletterDetailResponse;
use domain::Timestamp;
use domain::{
    ApiErrorCode, Comment, CommentId, CycleId, GroupId, ImageId, ImageMedia, ImageMimeType,
    ImagePurpose, LockedQuestion, MediaStatus, PollOption, PollOptionId, QuestionId, QuestionKind,
    Reaction, Response, ResponseId, ResponseStatus, Role, UserId,
};
use newsletters::handlers;
use newsletters::state::AppState;
use persistence::{engagement, newsletters as nl_repo, questions};
use pretty_assertions::assert_eq;

/// Bucket name the test state's `MediaUrls` presigns against.
const PROCESSED: &str = "test-processed";

fn state(repo: persistence::Repo) -> AppState {
    AppState {
        repo,
        media_urls: media_urls::MediaUrls::for_tests(PROCESSED),
    }
}

#[tokio::test]
async fn non_member_is_forbidden_on_list_and_detail() {
    let (_c, repo) = common::make_repo().await;
    let group = common::group("gnm", "u1");
    common::seed_group_and_membership(&repo, &group, "u1", Role::Admin).await;
    let voting = common::voting_newsletter("gnm", "202606");
    nl_repo::write_status_transition(&repo, &voting)
        .await
        .unwrap();

    let state = state(repo);
    let outsider = UserId::new("intruder");
    let group_id = GroupId::new("gnm");

    let list_err = handlers::list_newsletters(&state, &outsider, &group_id, None, 20, None)
        .await
        .expect_err("non-member must be refused");
    assert_eq!(list_err.code, ApiErrorCode::Forbidden);

    let detail_err =
        handlers::get_newsletter_detail(&state, &outsider, &group_id, &CycleId::new("202606"))
            .await
            .expect_err("non-member must be refused");
    assert_eq!(detail_err.code, ApiErrorCode::Forbidden);
}

#[tokio::test]
async fn get_newsletter_detail_404s_for_a_missing_cycle() {
    let (_c, repo) = common::make_repo().await;
    let group = common::group("g404", "u1");
    common::seed_group_and_membership(&repo, &group, "u1", Role::Admin).await;

    let state = state(repo);
    let err = handlers::get_newsletter_detail(
        &state,
        &UserId::new("u1"),
        &GroupId::new("g404"),
        &CycleId::new("202699"),
    )
    .await
    .expect_err("cycle does not exist");
    assert_eq!(err.code, ApiErrorCode::NotFound);
}

#[tokio::test]
async fn list_newsletters_reports_my_draft_published_and_answered_counts() {
    let (_c, repo) = common::make_repo().await;
    let group = common::group("gct", "u1");
    common::seed_group_and_membership(&repo, &group, "u1", Role::Admin).await;

    let mut open = common::voting_newsletter("gct", "202606");
    open.status = domain::NewsletterStatus::Open;
    open.locked_question_ids = vec![QuestionId::new("q1"), QuestionId::new("q2")];
    nl_repo::write_status_transition(&repo, &open)
        .await
        .unwrap();

    common::put_response(
        &repo,
        &Response {
            response_id: ResponseId::new("r1"),
            user_id: UserId::new("u1"),
            question_id: QuestionId::new("q1"),
            group_id: GroupId::new("gct"),
            cycle_id: CycleId::new("202606"),
            kind: QuestionKind::Text,
            status: ResponseStatus::Draft,
            body: Some("draft answer".into()),
            poll_option_id: None,
            image_media_ids: Vec::new(),
            updated_at: "2026-06-02T00:00:00Z".parse::<Timestamp>().unwrap(),
            published_at: None,
            reaction_count: 0,
        },
    )
    .await;
    // A whitespace-only draft is a draft, but not an answer.
    common::put_response(
        &repo,
        &Response {
            response_id: ResponseId::new("r2"),
            user_id: UserId::new("u1"),
            question_id: QuestionId::new("q2"),
            group_id: GroupId::new("gct"),
            cycle_id: CycleId::new("202606"),
            kind: QuestionKind::Text,
            status: ResponseStatus::Draft,
            body: Some("   ".into()),
            poll_option_id: None,
            image_media_ids: Vec::new(),
            updated_at: "2026-06-02T00:00:00Z".parse::<Timestamp>().unwrap(),
            published_at: None,
            reaction_count: 0,
        },
    )
    .await;

    let state = state(repo);
    let response = handlers::list_newsletters(
        &state,
        &UserId::new("u1"),
        &GroupId::new("gct"),
        None,
        20,
        None,
    )
    .await
    .unwrap();

    let item = response
        .items
        .iter()
        .find(|i| i.cycle_id == CycleId::new("202606"))
        .expect("the open cycle is in the list");
    assert_eq!(item.question_count, 2);
    assert_eq!(item.my_draft_count, 2);
    assert_eq!(item.my_published_count, 0);
    assert_eq!(item.my_answered_count, 1);
}

#[tokio::test]
async fn voting_detail_hydrates_the_candidate_pool() {
    let (_c, repo) = common::make_repo().await;
    let group = common::group("gvd", "u1");
    common::seed_group_and_membership(&repo, &group, "u1", Role::Admin).await;
    let voting = common::voting_newsletter("gvd", "202606");
    nl_repo::write_status_transition(&repo, &voting)
        .await
        .unwrap();
    persistence::users::put_user(&repo, &common::user("u1"))
        .await
        .unwrap();
    questions::put_candidate(&repo, &common::candidate("gvd", "202606", "q1", "u1", 5))
        .await
        .unwrap();

    let state = state(repo);
    let detail = handlers::get_newsletter_detail(
        &state,
        &UserId::new("u1"),
        &GroupId::new("gvd"),
        &CycleId::new("202606"),
    )
    .await
    .unwrap();

    match detail {
        NewsletterDetailResponse::Voting { candidates } => {
            assert_eq!(candidates.len(), 1);
            assert_eq!(candidates[0].vote_count, 5);
            assert_eq!(
                candidates[0].asked_by.as_ref().unwrap().user_id,
                UserId::new("u1")
            );
        }
        other => panic!("expected Voting, got {other:?}"),
    }
}

#[tokio::test]
async fn open_detail_shows_only_the_callers_own_draft() {
    let (_c, repo) = common::make_repo().await;
    let group = common::group("god", "u1");
    common::seed_group_and_membership(&repo, &group, "u1", Role::Admin).await;
    common::seed_group_and_membership(&repo, &group, "u2", Role::Member).await;
    for id in ["u1", "u2"] {
        persistence::users::put_user(&repo, &common::user(id))
            .await
            .unwrap();
    }

    let mut open = common::voting_newsletter("god", "202606");
    open.status = domain::NewsletterStatus::Open;
    open.locked_question_ids = vec![QuestionId::new("q1")];
    nl_repo::write_status_transition(&repo, &open)
        .await
        .unwrap();
    let lq = LockedQuestion {
        question_id: QuestionId::new("q1"),
        group_id: GroupId::new("god"),
        cycle_id: CycleId::new("202606"),
        kind: QuestionKind::Text,
        prompt: "Best hike?".into(),
        poll_options: None,
        display_order: 0,
        submitted_by: Some(UserId::new("u1")),
        is_anonymous: false,
        anonymous_votes: false,
        locked_at: "2026-06-01T00:00:00Z".parse::<Timestamp>().unwrap(),
    };
    put_locked_question_directly(&repo, &lq).await;

    common::put_response(
        &repo,
        &Response {
            response_id: ResponseId::new("r1"),
            user_id: UserId::new("u2"),
            question_id: QuestionId::new("q1"),
            group_id: GroupId::new("god"),
            cycle_id: CycleId::new("202606"),
            kind: QuestionKind::Text,
            status: ResponseStatus::Draft,
            body: Some("u2's secret draft".into()),
            poll_option_id: None,
            image_media_ids: Vec::new(),
            updated_at: "2026-06-02T00:00:00Z".parse::<Timestamp>().unwrap(),
            published_at: None,
            reaction_count: 0,
        },
    )
    .await;

    let state = state(repo);
    let detail_as_u1 = handlers::get_newsletter_detail(
        &state,
        &UserId::new("u1"),
        &GroupId::new("god"),
        &CycleId::new("202606"),
    )
    .await
    .unwrap();

    match detail_as_u1 {
        NewsletterDetailResponse::Open { questions, .. } => {
            assert_eq!(questions.len(), 1);
            assert!(
                questions[0].my_response.is_none(),
                "u1 has no draft; must not see u2's"
            );
            assert!(!questions[0].is_standing);
        }
        other => panic!("expected Open, got {other:?}"),
    }
}

/// The standing question (`docs/design/lifecycle.md` §5.2) always has a null
/// `askedBy` and `isAnonymous: false`, whatever its `submittedBy`, and is
/// distinguished from a promoted candidate only by `isStanding`.
#[tokio::test]
async fn open_detail_marks_the_standing_question() {
    let (_c, repo) = common::make_repo().await;
    let group = common::group("gstand", "u1");
    common::seed_group_and_membership(&repo, &group, "u1", Role::Admin).await;
    persistence::users::put_user(&repo, &common::user("u1"))
        .await
        .unwrap();

    let mut open = common::voting_newsletter("gstand", "202606");
    open.status = domain::NewsletterStatus::Open;
    open.locked_question_ids = vec![QuestionId::new("q-promoted"), QuestionId::new("q-standing")];
    nl_repo::write_status_transition(&repo, &open)
        .await
        .unwrap();

    let promoted = LockedQuestion {
        question_id: QuestionId::new("q-promoted"),
        group_id: GroupId::new("gstand"),
        cycle_id: CycleId::new("202606"),
        kind: QuestionKind::Text,
        prompt: "Best hike?".into(),
        poll_options: None,
        display_order: 0,
        submitted_by: Some(UserId::new("u1")),
        is_anonymous: false,
        anonymous_votes: false,
        locked_at: "2026-06-01T00:00:00Z".parse::<Timestamp>().unwrap(),
    };
    let standing = LockedQuestion {
        question_id: QuestionId::new("q-standing"),
        group_id: GroupId::new("gstand"),
        cycle_id: CycleId::new("202606"),
        kind: QuestionKind::Text,
        prompt: shared::config::STANDING_QUESTION_PROMPT.into(),
        poll_options: None,
        display_order: 1,
        submitted_by: None,
        is_anonymous: false,
        anonymous_votes: false,
        locked_at: "2026-06-01T00:00:00Z".parse::<Timestamp>().unwrap(),
    };
    for lq in [&promoted, &standing] {
        put_locked_question_directly(&repo, lq).await;
    }

    let state = state(repo);
    let detail = handlers::get_newsletter_detail(
        &state,
        &UserId::new("u1"),
        &GroupId::new("gstand"),
        &CycleId::new("202606"),
    )
    .await
    .unwrap();

    match detail {
        NewsletterDetailResponse::Open { questions, .. } => {
            assert_eq!(questions.len(), 2);
            assert!(!questions[0].is_standing);
            assert!(questions[1].is_standing);
            assert!(questions[1].asked_by.is_none());
            assert!(!questions[1].is_anonymous);
            assert_eq!(
                questions[1].prompt,
                shared::config::STANDING_QUESTION_PROMPT
            );
        }
        other => panic!("expected Open, got {other:?}"),
    }
}

#[tokio::test]
async fn published_detail_hydrates_answers_comments_and_reactions() {
    let (_c, repo) = common::make_repo().await;
    let group = common::group("gpd", "u1");
    common::seed_group_and_membership(&repo, &group, "u1", Role::Admin).await;
    common::seed_group_and_membership(&repo, &group, "u2", Role::Member).await;
    for id in ["u1", "u2"] {
        persistence::users::put_user(&repo, &common::user(id))
            .await
            .unwrap();
    }

    let mut published = common::voting_newsletter("gpd", "202606");
    published.status = domain::NewsletterStatus::Published;
    published.published_at = Some("2026-06-05T00:00:00Z".parse::<Timestamp>().unwrap());
    published.locked_question_ids = vec![QuestionId::new("q1"), QuestionId::new("q2")];
    nl_repo::write_status_transition(&repo, &published)
        .await
        .unwrap();

    let text_lq = LockedQuestion {
        question_id: QuestionId::new("q1"),
        group_id: GroupId::new("gpd"),
        cycle_id: CycleId::new("202606"),
        kind: QuestionKind::Text,
        prompt: "Best hike?".into(),
        poll_options: None,
        display_order: 0,
        submitted_by: Some(UserId::new("u1")),
        is_anonymous: false,
        anonymous_votes: false,
        locked_at: "2026-06-01T00:00:00Z".parse::<Timestamp>().unwrap(),
    };
    let poll_lq = LockedQuestion {
        question_id: QuestionId::new("q2"),
        group_id: GroupId::new("gpd"),
        cycle_id: CycleId::new("202606"),
        kind: QuestionKind::Poll,
        prompt: "Best trailhead?".into(),
        poll_options: Some(vec![
            PollOption {
                option_id: PollOptionId::new("opt-north"),
                label: "North lot".into(),
            },
            PollOption {
                option_id: PollOptionId::new("opt-south"),
                label: "South lot".into(),
            },
        ]),
        display_order: 1,
        submitted_by: Some(UserId::new("u2")),
        is_anonymous: true,
        anonymous_votes: false,
        locked_at: "2026-06-01T00:00:00Z".parse::<Timestamp>().unwrap(),
    };
    for lq in [&text_lq, &poll_lq] {
        put_locked_question_directly(&repo, lq).await;
    }

    common::put_response(
        &repo,
        &Response {
            response_id: ResponseId::new("r1"),
            user_id: UserId::new("u2"),
            question_id: QuestionId::new("q1"),
            group_id: GroupId::new("gpd"),
            cycle_id: CycleId::new("202606"),
            kind: QuestionKind::Text,
            status: ResponseStatus::Published,
            body: Some("Lake 22, hands down.".into()),
            poll_option_id: None,
            image_media_ids: Vec::new(),
            updated_at: "2026-06-03T00:00:00Z".parse::<Timestamp>().unwrap(),
            published_at: Some("2026-06-03T00:00:00Z".parse::<Timestamp>().unwrap()),
            reaction_count: 0,
        },
    )
    .await;
    common::put_response(
        &repo,
        &Response {
            response_id: ResponseId::new("r2"),
            user_id: UserId::new("u1"),
            question_id: QuestionId::new("q2"),
            group_id: GroupId::new("gpd"),
            cycle_id: CycleId::new("202606"),
            kind: QuestionKind::Poll,
            status: ResponseStatus::Published,
            body: None,
            poll_option_id: Some(PollOptionId::new("opt-north")),
            image_media_ids: Vec::new(),
            updated_at: "2026-06-03T00:00:00Z".parse::<Timestamp>().unwrap(),
            published_at: Some("2026-06-03T00:00:00Z".parse::<Timestamp>().unwrap()),
            reaction_count: 0,
        },
    )
    .await;

    engagement::put_comment(
        &repo,
        &Comment {
            comment_id: CommentId::new("c1"),
            group_id: GroupId::new("gpd"),
            cycle_id: CycleId::new("202606"),
            question_id: QuestionId::new("q1"),
            answer_user_id: UserId::new("u2"),
            author_user_id: UserId::new("u1"),
            body: "Nice answer!".into(),
            image_media_id: None,
            created_at: "2026-06-04T00:00:00Z".parse::<Timestamp>().unwrap(),
            edited_at: None,
            deleted_at: None,
        },
    )
    .await
    .unwrap();
    engagement::put_reaction(
        &repo,
        &Reaction {
            group_id: GroupId::new("gpd"),
            cycle_id: CycleId::new("202606"),
            question_id: QuestionId::new("q1"),
            answer_user_id: UserId::new("u2"),
            reactor_user_id: UserId::new("u1"),
            emoji: "🔥".into(),
            created_at: "2026-06-04T00:00:00Z".parse::<Timestamp>().unwrap(),
        },
    )
    .await
    .unwrap();

    let state = state(repo);
    let detail = handlers::get_newsletter_detail(
        &state,
        &UserId::new("u1"),
        &GroupId::new("gpd"),
        &CycleId::new("202606"),
    )
    .await
    .unwrap();

    match detail {
        NewsletterDetailResponse::Published { questions, .. } => {
            assert_eq!(questions.len(), 2);

            let text_q = &questions[0];
            assert!(!text_q.is_standing);
            let answers = text_q.answers.as_ref().expect("text question has answers");
            assert_eq!(answers.len(), 1);
            assert_eq!(answers[0].body.as_deref(), Some("Lake 22, hands down."));
            assert_eq!(answers[0].comments.len(), 1);
            assert_eq!(answers[0].reaction_groups.len(), 1);
            assert_eq!(answers[0].reaction_groups[0].emoji, "🔥");
            assert_eq!(answers[0].reaction_groups[0].count, 1);
            assert!(answers[0].reaction_groups[0].reacted_by_me);

            let poll_q = &questions[1];
            assert!(!poll_q.is_standing);
            assert!(poll_q.is_anonymous);
            // The caller (u1) is a group admin, and an anonymous question still
            // carries no name for admins.
            assert!(poll_q.asked_by.is_none());
        }
        other => panic!("expected Published, got {other:?}"),
    }
}

/// The standing question keeps `isStanding: true`, a null `askedBy` and
/// `isAnonymous: false` once the edition is published too.
#[tokio::test]
async fn published_detail_marks_the_standing_question() {
    let (_c, repo) = common::make_repo().await;
    let group = common::group("gstandpub", "u1");
    common::seed_group_and_membership(&repo, &group, "u1", Role::Admin).await;
    persistence::users::put_user(&repo, &common::user("u1"))
        .await
        .unwrap();

    let mut published = common::voting_newsletter("gstandpub", "202606");
    published.status = domain::NewsletterStatus::Published;
    published.published_at = Some("2026-06-05T00:00:00Z".parse::<Timestamp>().unwrap());
    published.locked_question_ids = vec![QuestionId::new("q-standing")];
    nl_repo::write_status_transition(&repo, &published)
        .await
        .unwrap();

    let standing = LockedQuestion {
        question_id: QuestionId::new("q-standing"),
        group_id: GroupId::new("gstandpub"),
        cycle_id: CycleId::new("202606"),
        kind: QuestionKind::Text,
        prompt: shared::config::STANDING_QUESTION_PROMPT.into(),
        poll_options: None,
        display_order: 0,
        submitted_by: None,
        is_anonymous: false,
        anonymous_votes: false,
        locked_at: "2026-06-01T00:00:00Z".parse::<Timestamp>().unwrap(),
    };
    put_locked_question_directly(&repo, &standing).await;

    common::put_response(
        &repo,
        &Response {
            response_id: ResponseId::new("r1"),
            user_id: UserId::new("u1"),
            question_id: QuestionId::new("q-standing"),
            group_id: GroupId::new("gstandpub"),
            cycle_id: CycleId::new("202606"),
            kind: QuestionKind::Text,
            status: ResponseStatus::Published,
            body: Some("Nothing much, just the usual.".into()),
            poll_option_id: None,
            image_media_ids: Vec::new(),
            updated_at: "2026-06-03T00:00:00Z".parse::<Timestamp>().unwrap(),
            published_at: Some("2026-06-03T00:00:00Z".parse::<Timestamp>().unwrap()),
            reaction_count: 0,
        },
    )
    .await;

    let state = state(repo);
    let detail = handlers::get_newsletter_detail(
        &state,
        &UserId::new("u1"),
        &GroupId::new("gstandpub"),
        &CycleId::new("202606"),
    )
    .await
    .unwrap();

    match detail {
        NewsletterDetailResponse::Published { questions, .. } => {
            assert_eq!(questions.len(), 1);
            assert!(questions[0].is_standing);
            assert!(questions[0].asked_by.is_none());
            assert!(!questions[0].is_anonymous);
            let answers = questions[0]
                .answers
                .as_ref()
                .expect("text question has answers");
            assert_eq!(answers.len(), 1);
        }
        other => panic!("expected Published, got {other:?}"),
    }
}

fn ready_image(image_id: &str, owner: &str, purpose: ImagePurpose) -> ImageMedia {
    ImageMedia {
        image_id: ImageId::new(image_id),
        user_id: UserId::new(owner),
        group_id: GroupId::new("gpi"),
        cycle_id: CycleId::new("202606"),
        question_id: Some(QuestionId::new("q1")),
        purpose,
        mime_type: ImageMimeType::Jpeg,
        original_key: format!("uploads/{image_id}.jpg"),
        display_key: Some(format!("img/gpi/{image_id}/display.webp")),
        thumb_key: Some(format!("img/gpi/{image_id}/thumb.webp")),
        status: MediaStatus::Ready,
        bytes: 1000,
        width: Some(1200),
        height: Some(800),
        caption: None,
        uploaded_at: "2026-06-02T00:00:00Z".parse::<Timestamp>().unwrap(),
        processed_at: Some("2026-06-02T00:01:00Z".parse::<Timestamp>().unwrap()),
        error_message: None,
        attached_comment_id: None,
    }
}

fn published_text(user: &str, response_id: &str, images: &[&str]) -> Response {
    Response {
        response_id: ResponseId::new(response_id),
        user_id: UserId::new(user),
        question_id: QuestionId::new("q1"),
        group_id: GroupId::new("gpi"),
        cycle_id: CycleId::new("202606"),
        kind: QuestionKind::Text,
        status: ResponseStatus::Published,
        body: Some(format!("{user}'s answer")),
        poll_option_id: None,
        image_media_ids: images.iter().map(|id| ImageId::new(*id)).collect(),
        updated_at: "2026-06-03T00:00:00Z".parse::<Timestamp>().unwrap(),
        published_at: Some("2026-06-03T00:00:00Z".parse::<Timestamp>().unwrap()),
        reaction_count: 0,
    }
}

fn comment_on_u2(comment_id: &str, author: &str, image: Option<&str>, hour: u32) -> Comment {
    Comment {
        comment_id: CommentId::new(comment_id),
        group_id: GroupId::new("gpi"),
        cycle_id: CycleId::new("202606"),
        question_id: QuestionId::new("q1"),
        answer_user_id: UserId::new("u2"),
        author_user_id: UserId::new(author),
        body: format!("comment {comment_id}"),
        image_media_id: image.map(ImageId::new),
        created_at: format!("2026-06-04T{hour:02}:00:00Z")
            .parse::<Timestamp>()
            .unwrap(),
        edited_at: None,
        deleted_at: None,
    }
}

/// The published edition is read in batched waves; this pins what the old
/// per-answer reads produced: answer order, draft exclusion, image order with
/// non-ready images skipped, comment images, `[deleted]` placeholders and
/// poll tallies.
#[tokio::test]
async fn published_detail_hydrates_images_and_deleted_comments_across_answers() {
    let (_c, repo) = common::make_repo().await;
    let group = common::group("gpi", "u1");
    common::seed_group_and_membership(&repo, &group, "u1", Role::Admin).await;
    for id in ["u2", "u3"] {
        common::seed_group_and_membership(&repo, &group, id, Role::Member).await;
    }
    for id in ["u1", "u2", "u3"] {
        persistence::users::put_user(&repo, &common::user(id))
            .await
            .unwrap();
    }

    let mut published = common::voting_newsletter("gpi", "202606");
    published.status = domain::NewsletterStatus::Published;
    published.published_at = Some("2026-06-05T00:00:00Z".parse::<Timestamp>().unwrap());
    published.locked_question_ids = vec![QuestionId::new("q1"), QuestionId::new("q2")];
    nl_repo::write_status_transition(&repo, &published)
        .await
        .unwrap();

    let text_lq = LockedQuestion {
        question_id: QuestionId::new("q1"),
        group_id: GroupId::new("gpi"),
        cycle_id: CycleId::new("202606"),
        kind: QuestionKind::Text,
        prompt: "Best hike?".into(),
        poll_options: None,
        display_order: 0,
        submitted_by: Some(UserId::new("u1")),
        is_anonymous: false,
        anonymous_votes: false,
        locked_at: "2026-06-01T00:00:00Z".parse::<Timestamp>().unwrap(),
    };
    let poll_lq = LockedQuestion {
        question_id: QuestionId::new("q2"),
        group_id: GroupId::new("gpi"),
        cycle_id: CycleId::new("202606"),
        kind: QuestionKind::Poll,
        prompt: "Best trailhead?".into(),
        poll_options: Some(vec![
            PollOption {
                option_id: PollOptionId::new("opt-a"),
                label: "North lot".into(),
            },
            PollOption {
                option_id: PollOptionId::new("opt-b"),
                label: "South lot".into(),
            },
        ]),
        display_order: 1,
        submitted_by: Some(UserId::new("u2")),
        is_anonymous: false,
        anonymous_votes: false,
        locked_at: "2026-06-01T00:00:00Z".parse::<Timestamp>().unwrap(),
    };
    for lq in [&text_lq, &poll_lq] {
        put_locked_question_directly(&repo, lq).await;
    }

    for img in [
        ready_image("img-a", "u2", ImagePurpose::Response),
        ready_image("img-b", "u2", ImagePurpose::Response),
        ImageMedia {
            status: MediaStatus::Pending,
            ..ready_image("img-pending", "u2", ImagePurpose::Response)
        },
        ImageMedia {
            caption: Some("trail".into()),
            ..ready_image("img-c", "u3", ImagePurpose::Comment)
        },
        ready_image("img-d", "u1", ImagePurpose::Comment),
    ] {
        persistence::media::put_image(&repo, &img).await.unwrap();
    }

    common::put_response(
        &repo,
        &published_text("u2", "r-u2", &["img-b", "img-pending", "img-a"]),
    )
    .await;
    common::put_response(&repo, &published_text("u3", "r-u3", &[])).await;
    common::put_response(
        &repo,
        &Response {
            status: ResponseStatus::Draft,
            published_at: None,
            ..published_text("u1", "r-u1", &[])
        },
    )
    .await;
    for (user, option) in [("u1", "opt-b"), ("u2", "opt-a"), ("u3", "opt-a")] {
        common::put_response(
            &repo,
            &Response {
                response_id: ResponseId::new(format!("p-{user}")),
                question_id: QuestionId::new("q2"),
                kind: QuestionKind::Poll,
                body: None,
                poll_option_id: Some(PollOptionId::new(option)),
                ..published_text(user, "unused", &[])
            },
        )
        .await;
    }

    engagement::put_comment(&repo, &comment_on_u2("c1", "u3", Some("img-c"), 1))
        .await
        .unwrap();
    engagement::put_comment(
        &repo,
        &Comment {
            deleted_at: Some("2026-06-04T03:00:00Z".parse::<Timestamp>().unwrap()),
            ..comment_on_u2("c2", "u1", Some("img-d"), 2)
        },
    )
    .await
    .unwrap();

    let state = AppState {
        repo,
        media_urls: media_urls::MediaUrls::for_tests(PROCESSED),
    };
    let detail = handlers::get_newsletter_detail(
        &state,
        &UserId::new("u1"),
        &GroupId::new("gpi"),
        &CycleId::new("202606"),
    )
    .await
    .unwrap();

    let NewsletterDetailResponse::Published { questions, .. } = detail else {
        panic!("expected Published, got {detail:?}");
    };
    assert_eq!(questions.len(), 2);

    let answers = questions[0].answers.as_ref().expect("text answers");
    let authors: Vec<&str> = answers.iter().map(|a| a.user_id.as_str()).collect();
    assert_eq!(authors, vec!["u2", "u3"], "AP14 order, draft excluded");

    let u2 = &answers[0];
    let image_ids: Vec<&str> = u2.images.iter().map(|i| i.image_id.as_str()).collect();
    assert_eq!(
        image_ids,
        vec!["img-b", "img-a"],
        "request order, pending skipped"
    );
    assert!(u2.images[0]
        .display_url
        .starts_with(&format!("https://{PROCESSED}.s3.us-east-1.amazonaws.com/")));

    assert_eq!(u2.comments.len(), 2);
    let live = &u2.comments[0];
    assert_eq!(live.comment_id.as_str(), "c1");
    assert_eq!(live.body, "comment c1");
    let live_image = live.image.as_ref().expect("ready comment image hydrated");
    assert_eq!(live_image.caption.as_deref(), Some("trail"));
    let deleted = &u2.comments[1];
    assert_eq!(deleted.comment_id.as_str(), "c2");
    assert!(deleted.deleted_at.is_some());
    assert_eq!(deleted.body, "");
    assert!(deleted.image.is_none());

    assert!(answers[1].images.is_empty());
    assert!(answers[1].comments.is_empty());

    let poll = &questions[1];
    let tallies: Vec<(&str, u32)> = poll
        .options
        .as_ref()
        .expect("poll options")
        .iter()
        .map(|o| (o.option_id.as_str(), o.vote_count))
        .collect();
    assert_eq!(tallies, vec![("opt-a", 2), ("opt-b", 1)]);
    assert_eq!(
        poll.my_vote_option_id.as_ref().map(PollOptionId::as_str),
        Some("opt-b")
    );
}

async fn put_locked_question_directly(repo: &persistence::Repo, lq: &LockedQuestion) {
    use aws_sdk_dynamodb::types::AttributeValue;
    use persistence::keys::{attr, locked_pk, locked_sk};

    let mut item: std::collections::HashMap<String, AttributeValue> =
        serde_dynamo::to_item(lq).expect("locked question serializes");
    item.insert(
        attr::PK.into(),
        AttributeValue::S(locked_pk(&lq.group_id, &lq.cycle_id)),
    );
    item.insert(
        attr::SK.into(),
        AttributeValue::S(locked_sk(&lq.question_id)),
    );
    item.insert(
        attr::ENTITY.into(),
        AttributeValue::S("LockedQuestion".into()),
    );
    repo.client
        .put_item()
        .table_name(&repo.table)
        .set_item(Some(item))
        .send()
        .await
        .expect("locked question written");
}

// ---------- poll voters and `anonymousVotes` (`docs/design/engagement.md` §3.5) ----------

fn poll_lq(group: &str, anonymous_votes: bool) -> LockedQuestion {
    LockedQuestion {
        question_id: QuestionId::new("qp"),
        group_id: GroupId::new(group),
        cycle_id: CycleId::new("202606"),
        kind: QuestionKind::Poll,
        prompt: "Best trailhead?".into(),
        poll_options: Some(vec![
            PollOption {
                option_id: PollOptionId::new("opt-north"),
                label: "North lot".into(),
            },
            PollOption {
                option_id: PollOptionId::new("opt-south"),
                label: "South lot".into(),
            },
        ]),
        display_order: 0,
        submitted_by: Some(UserId::new("u1")),
        is_anonymous: false,
        anonymous_votes,
        locked_at: "2026-06-01T00:00:00Z".parse::<Timestamp>().unwrap(),
    }
}

fn poll_vote(group: &str, user: &str, option: &str) -> Response {
    Response {
        response_id: ResponseId::new(format!("r-{user}")),
        user_id: UserId::new(user),
        question_id: QuestionId::new("qp"),
        group_id: GroupId::new(group),
        cycle_id: CycleId::new("202606"),
        kind: QuestionKind::Poll,
        status: ResponseStatus::Published,
        body: None,
        poll_option_id: Some(PollOptionId::new(option)),
        image_media_ids: Vec::new(),
        updated_at: "2026-06-03T00:00:00Z".parse::<Timestamp>().unwrap(),
        published_at: Some("2026-06-03T00:00:00Z".parse::<Timestamp>().unwrap()),
        reaction_count: 0,
    }
}

/// Seeds a group whose members are u1 (admin) and u2; u3 and u4 voted but only
/// have profiles (they have left the group). Returns the repo.
async fn seed_poll_edition(
    group_id: &str,
    status: domain::NewsletterStatus,
    anonymous_votes: bool,
) -> (persistence::test_factories::TestTable, persistence::Repo) {
    let (c, repo) = common::make_repo().await;
    let group = common::group(group_id, "u1");
    common::seed_group_and_membership(&repo, &group, "u1", Role::Admin).await;
    common::seed_group_and_membership(&repo, &group, "u2", Role::Member).await;
    for (id, name) in [
        ("u1", "zed"),
        ("u2", "Bob"),
        ("u3", "alice"),
        ("u4", "Alice"),
    ] {
        let mut user = common::user(id);
        user.display_name = name.into();
        persistence::users::put_user(&repo, &user).await.unwrap();
    }

    let mut nl = common::voting_newsletter(group_id, "202606");
    nl.status = status;
    if status == domain::NewsletterStatus::Published {
        nl.published_at = Some("2026-06-05T00:00:00Z".parse::<Timestamp>().unwrap());
    }
    nl.locked_question_ids = vec![QuestionId::new("qp")];
    nl_repo::write_status_transition(&repo, &nl).await.unwrap();

    put_locked_question_directly(&repo, &poll_lq(group_id, anonymous_votes)).await;
    for (user, option) in [
        ("u1", "opt-north"),
        ("u2", "opt-north"),
        ("u3", "opt-south"),
        ("u4", "opt-north"),
    ] {
        common::put_response(&repo, &poll_vote(group_id, user, option)).await;
    }
    (c, repo)
}

#[tokio::test]
async fn published_poll_lists_sorted_voters_including_former_members() {
    let (_c, repo) = seed_poll_edition("gpv1", domain::NewsletterStatus::Published, false).await;
    let state = state(repo);
    let detail = handlers::get_newsletter_detail(
        &state,
        &UserId::new("u2"),
        &GroupId::new("gpv1"),
        &CycleId::new("202606"),
    )
    .await
    .unwrap();
    let NewsletterDetailResponse::Published { questions, .. } = detail else {
        panic!("expected Published");
    };
    let q = &questions[0];
    assert_eq!(q.anonymous_votes, Some(false));
    let options = q.options.as_ref().unwrap();
    let names = |i: usize| -> Vec<(String, String)> {
        options[i]
            .voters
            .iter()
            .map(|v| (v.display_name.clone(), v.user_id.as_str().to_owned()))
            .collect()
    };
    assert_eq!(options[0].vote_count, 3);
    // Case-insensitive name order, then user id: "Alice"(u4), Bob, zed.
    assert_eq!(
        names(0),
        vec![
            ("Alice".to_owned(), "u4".to_owned()),
            ("Bob".to_owned(), "u2".to_owned()),
            ("zed".to_owned(), "u1".to_owned()),
        ]
    );
    // u3 is not a member any more and is still listed with their name.
    assert_eq!(options[1].vote_count, 1);
    assert_eq!(names(1), vec![("alice".to_owned(), "u3".to_owned())]);
}

#[tokio::test]
async fn published_anonymous_poll_has_totals_but_no_voters() {
    let (_c, repo) = seed_poll_edition("gpv2", domain::NewsletterStatus::Published, true).await;
    let state = state(repo);
    let detail = handlers::get_newsletter_detail(
        &state,
        &UserId::new("u2"),
        &GroupId::new("gpv2"),
        &CycleId::new("202606"),
    )
    .await
    .unwrap();
    let NewsletterDetailResponse::Published { questions, .. } = detail else {
        panic!("expected Published");
    };
    let q = &questions[0];
    assert_eq!(q.anonymous_votes, Some(true));
    let options = q.options.as_ref().unwrap();
    assert_eq!(options[0].vote_count, 3);
    assert_eq!(options[1].vote_count, 1);
    assert!(options.iter().all(|o| o.voters.is_empty()));
    assert_eq!(
        q.my_vote_option_id.as_ref().map(PollOptionId::as_str),
        Some("opt-north")
    );
    // The wire form always carries `voters`, here empty.
    let json = serde_json::to_value(options[0].clone()).unwrap();
    assert_eq!(json["voters"], serde_json::json!([]));
}

#[tokio::test]
async fn open_poll_shows_anonymous_votes_and_no_voters() {
    let (_c, repo) = seed_poll_edition("gpv3", domain::NewsletterStatus::Open, false).await;
    let state = state(repo);
    let detail = handlers::get_newsletter_detail(
        &state,
        &UserId::new("u2"),
        &GroupId::new("gpv3"),
        &CycleId::new("202606"),
    )
    .await
    .unwrap();
    let NewsletterDetailResponse::Open { questions, .. } = detail else {
        panic!("expected Open");
    };
    assert_eq!(questions[0].anonymous_votes, Some(false));
    let json = serde_json::to_value(&questions[0]).unwrap();
    assert!(!json.to_string().contains("voters"));
}

#[tokio::test]
async fn text_questions_carry_no_anonymous_votes() {
    let (_c, repo) = common::make_repo().await;
    let group = common::group("gpv4", "u1");
    common::seed_group_and_membership(&repo, &group, "u1", Role::Admin).await;
    persistence::users::put_user(&repo, &common::user("u1"))
        .await
        .unwrap();
    let mut published = common::voting_newsletter("gpv4", "202606");
    published.status = domain::NewsletterStatus::Published;
    published.published_at = Some("2026-06-05T00:00:00Z".parse::<Timestamp>().unwrap());
    published.locked_question_ids = vec![QuestionId::new("qt")];
    nl_repo::write_status_transition(&repo, &published)
        .await
        .unwrap();
    let mut lq = poll_lq("gpv4", true);
    lq.question_id = QuestionId::new("qt");
    lq.kind = QuestionKind::Text;
    lq.poll_options = None;
    put_locked_question_directly(&repo, &lq).await;

    let state = state(repo);
    let detail = handlers::get_newsletter_detail(
        &state,
        &UserId::new("u1"),
        &GroupId::new("gpv4"),
        &CycleId::new("202606"),
    )
    .await
    .unwrap();
    let NewsletterDetailResponse::Published { questions, .. } = detail else {
        panic!("expected Published");
    };
    assert_eq!(questions[0].anonymous_votes, None);
    let json = serde_json::to_value(&questions[0]).unwrap();
    assert!(json.get("anonymousVotes").is_none());
}
