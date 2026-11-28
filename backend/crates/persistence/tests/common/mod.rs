//! Shared helpers for DDB-local integration tests.
#![allow(dead_code)]
//!
//! Each test calls `make_repo()`, which creates a uniquely-named table on the
//! shared DynamoDB Local. The caller must keep the returned
//! `TestTable` alive for the duration of the test (prefix it with `_`).

use domain::*;
use persistence::test_factories::TestTable;
use persistence::Repo;

pub async fn make_repo() -> (TestTable, Repo) {
    persistence::test_factories::make_test_repo().await
}

/// Parses a fixed test instant. Panics on a bad literal, which is a
/// programmer error in a test, not a runtime condition.
pub fn utc(s: &str) -> Timestamp {
    s.parse().expect("valid test timestamp")
}

// ── Factories ────────────────────────────────────────────────────────────────

pub fn user(user_id: &str) -> User {
    User {
        user_id: UserId::new(user_id),
        cognito_sub: CognitoSub::new(format!("sub-{user_id}")),
        email: format!("{user_id}@example.com"),
        display_name: format!("User {user_id}"),
        avatar_color: "grape".into(),
        avatar_media_id: None,
        created_at: utc("2026-01-01T00:00:00Z"),
        last_login_at: utc("2026-01-01T00:00:00Z"),
    }
}

pub fn group(group_id: &str, created_by: &str) -> Group {
    Group {
        group_id: GroupId::new(group_id),
        name: format!("Group {group_id}"),
        timezone: "America/New_York".into(),
        cycle_settings: CycleSettings {
            questions_per_cycle: 5,
            votes_per_user_per_cycle: 3,
            response_window_days: 4,
            auto_publish: true,
        },
        notification_settings: NotificationSettings {
            offsets_hours_before_close: vec![24, 2],
            on_cycle_open: true,
        },
        member_count: 1,
        member_soft_cap: 20,
        gradient: "grape-sky".into(),
        created_at: utc("2026-01-01T00:00:00Z"),
        created_by: UserId::new(created_by),
    }
}

pub fn membership(user_id: &str, group_id: &str, role: Role) -> GroupMembership {
    GroupMembership {
        user_id: UserId::new(user_id),
        group_id: GroupId::new(group_id),
        role,
        joined_at: utc("2026-01-01T00:00:00Z"),
    }
}

pub fn invite(code: &str, group_id: &str, created_by: &str) -> Invite {
    Invite {
        code: InviteCode::new(code),
        group_id: GroupId::new(group_id),
        created_by: UserId::new(created_by),
        created_at: utc("2026-06-01T00:00:00Z"),
        expires_at: utc("2026-06-08T00:00:00Z"),
        status: InviteStatus::Pending,
        consumed_by: None,
        consumed_at: None,
        role_on_redeem: Role::Member,
        bound_email: None,
    }
}

pub fn voting_newsletter(group_id: &str, cycle_id: &str) -> Newsletter {
    let open = utc("2026-06-01T00:00:00Z");
    let close = utc("2026-06-05T00:00:00Z");
    Newsletter {
        group_id: GroupId::new(group_id),
        cycle_id: CycleId::new(cycle_id),
        status: NewsletterStatus::Voting,
        vote_window_open_at: utc("2026-05-01T00:00:00Z"),
        vote_window_close_at: open,
        response_open_at: open,
        response_close_at: close,
        published_at: None,
        next_transition_at: Some(open),
        locked_question_ids: Vec::new(),
        notified_offsets_hours: Vec::new(),
        notified_on_open: false,
        questions_per_cycle: None,
        votes_per_user_per_cycle: None,
    }
}

pub fn candidate(
    group_id: &str,
    cycle_id: &str,
    question_id: &str,
    submitter: &str,
    votes: u32,
) -> CandidateQuestion {
    CandidateQuestion {
        question_id: QuestionId::new(question_id),
        group_id: GroupId::new(group_id),
        next_cycle_id: CycleId::new(cycle_id),
        kind: QuestionKind::Text,
        prompt: "What's your favorite hike?".into(),
        poll_options: None,
        vote_count: votes,
        submitted_by: UserId::new(submitter),
        is_anonymous: false,
        anonymous_votes: false,
        submitted_at: utc("2026-05-15T00:00:00Z"),
    }
}

pub fn vote(user_id: &str, group_id: &str, cycle_id: &str, question_id: &str) -> CandidateVote {
    CandidateVote {
        user_id: UserId::new(user_id),
        group_id: GroupId::new(group_id),
        cycle_id: CycleId::new(cycle_id),
        question_id: QuestionId::new(question_id),
        voted_at: utc("2026-05-15T12:00:00Z"),
    }
}

pub fn locked_question(
    group_id: &str,
    cycle_id: &str,
    question_id: &str,
    submitter: &str,
) -> LockedQuestion {
    LockedQuestion {
        question_id: QuestionId::new(question_id),
        group_id: GroupId::new(group_id),
        cycle_id: CycleId::new(cycle_id),
        kind: QuestionKind::Text,
        prompt: "What's your favorite hike?".into(),
        poll_options: None,
        display_order: 0,
        submitted_by: Some(UserId::new(submitter)),
        is_anonymous: false,
        anonymous_votes: false,
        locked_at: utc("2026-06-01T00:00:00Z"),
    }
}

pub fn standing_locked_question(
    group_id: &str,
    cycle_id: &str,
    question_id: &str,
    display_order: u32,
) -> LockedQuestion {
    LockedQuestion {
        question_id: QuestionId::new(question_id),
        group_id: GroupId::new(group_id),
        cycle_id: CycleId::new(cycle_id),
        kind: QuestionKind::Text,
        prompt: shared::config::STANDING_QUESTION_PROMPT.into(),
        poll_options: None,
        display_order,
        submitted_by: None,
        is_anonymous: false,
        anonymous_votes: false,
        locked_at: utc("2026-06-01T00:00:00Z"),
    }
}

pub fn draft_response(
    group_id: &str,
    cycle_id: &str,
    question_id: &str,
    user_id: &str,
) -> Response {
    Response {
        response_id: ResponseId::new("resp-01"),
        user_id: UserId::new(user_id),
        question_id: QuestionId::new(question_id),
        group_id: GroupId::new(group_id),
        cycle_id: CycleId::new(cycle_id),
        kind: QuestionKind::Text,
        status: ResponseStatus::Draft,
        body: Some("My draft answer".into()),
        poll_option_id: None,
        image_media_ids: Vec::new(),
        updated_at: utc("2026-06-02T00:00:00Z"),
        published_at: None,
        reaction_count: 0,
    }
}

pub fn comment(
    group_id: &str,
    cycle_id: &str,
    question_id: &str,
    answer_user_id: &str,
    author_user_id: &str,
    comment_id: &str,
) -> Comment {
    Comment {
        comment_id: CommentId::new(comment_id),
        group_id: GroupId::new(group_id),
        cycle_id: CycleId::new(cycle_id),
        question_id: QuestionId::new(question_id),
        answer_user_id: UserId::new(answer_user_id),
        author_user_id: UserId::new(author_user_id),
        body: "Nice answer!".into(),
        image_media_id: None,
        created_at: utc("2026-06-06T10:00:00Z"),
        edited_at: None,
        deleted_at: None,
    }
}

pub fn reaction(
    group_id: &str,
    cycle_id: &str,
    question_id: &str,
    answer_user_id: &str,
    reactor_user_id: &str,
) -> Reaction {
    Reaction {
        group_id: GroupId::new(group_id),
        cycle_id: CycleId::new(cycle_id),
        question_id: QuestionId::new(question_id),
        answer_user_id: UserId::new(answer_user_id),
        reactor_user_id: UserId::new(reactor_user_id),
        emoji: "❤️".into(),
        created_at: utc("2026-06-06T10:00:00Z"),
    }
}

pub fn image_media(group_id: &str, cycle_id: &str, image_id: &str, user_id: &str) -> ImageMedia {
    ImageMedia {
        image_id: ImageId::new(image_id),
        user_id: UserId::new(user_id),
        group_id: GroupId::new(group_id),
        cycle_id: CycleId::new(cycle_id),
        question_id: None,
        purpose: ImagePurpose::Response,
        mime_type: ImageMimeType::Jpeg,
        original_key: format!("images/{image_id}/orig.jpg"),
        display_key: None,
        thumb_key: None,
        status: MediaStatus::Pending,
        bytes: 12345,
        width: None,
        height: None,
        caption: None,
        uploaded_at: utc("2026-06-02T12:00:00Z"),
        processed_at: None,
        error_message: None,
        attached_comment_id: None,
    }
}

pub fn avatar_media(user_id: &str, avatar_id: &str) -> AvatarMedia {
    AvatarMedia {
        avatar_id: AvatarId::new(avatar_id),
        user_id: UserId::new(user_id),
        mime_type: ImageMimeType::Jpeg,
        original_key: format!("avatars/{avatar_id}/orig.jpg"),
        display_key: None,
        status: MediaStatus::Pending,
        bytes: 5678,
        uploaded_at: utc("2026-06-02T12:00:00Z"),
        processed_at: None,
        error_message: None,
    }
}

pub fn push_subscription(user_id: &str, endpoint_hash: &str) -> PushSubscription {
    PushSubscription {
        user_id: UserId::new(user_id),
        endpoint_hash: endpoint_hash.into(),
        endpoint: format!("https://push.example.com/{endpoint_hash}"),
        p256dh: "abc123".into(),
        auth: "secret".into(),
        created_at: utc("2026-06-01T00:00:00Z"),
        last_success_at: None,
        failure_count: 0,
        user_agent: "Mozilla/5.0".into(),
    }
}

pub fn notification_pref(user_id: &str, group_id: &str) -> NotificationPref {
    NotificationPref {
        user_id: UserId::new(user_id),
        group_id: GroupId::new(group_id),
        cycle_open: true,
        deadline_reminders: true,
    }
}

/// Write a `Response` row directly, bypassing `responses::save_response`'s
/// transaction (open-cycle condition check, sticky-publish `if_not_exists`
/// tricks). For seeding fixtures only — production writes always go through
/// `save_response`.
pub async fn put_response(repo: &Repo, r: &Response) {
    use aws_sdk_dynamodb::types::AttributeValue;
    use persistence::keys::{attr, response_gsi1pk, response_gsi1sk, response_pk, response_sk};

    let mut item: std::collections::HashMap<String, AttributeValue> =
        serde_dynamo::to_item(r).expect("response serializes");
    item.insert(
        attr::PK.into(),
        AttributeValue::S(response_pk(&r.group_id, &r.cycle_id, &r.question_id)),
    );
    item.insert(attr::SK.into(), AttributeValue::S(response_sk(&r.user_id)));
    item.insert(
        attr::GSI1PK.into(),
        AttributeValue::S(response_gsi1pk(&r.user_id, &r.cycle_id)),
    );
    item.insert(
        attr::GSI1SK.into(),
        AttributeValue::S(response_gsi1sk(&r.question_id)),
    );
    item.insert(attr::ENTITY.into(), AttributeValue::S("Response".into()));

    repo.client
        .put_item()
        .table_name(&repo.table)
        .set_item(Some(item))
        .send()
        .await
        .expect("response written");
}

/// Write a membership item directly. The persistence crate exposes no bare
/// `put_membership` — production writes go through the invite transaction.
pub async fn put_membership(repo: &Repo, m: &GroupMembership) {
    use aws_sdk_dynamodb::types::AttributeValue;
    use persistence::keys::{attr, membership_gsi1pk, membership_gsi1sk, membership_sk, user_pk};

    let mut item: std::collections::HashMap<String, AttributeValue> =
        serde_dynamo::to_item(m).expect("membership serializes");
    item.insert(attr::PK.into(), AttributeValue::S(user_pk(&m.user_id)));
    item.insert(
        attr::SK.into(),
        AttributeValue::S(membership_sk(&m.group_id)),
    );
    item.insert(
        attr::GSI1PK.into(),
        AttributeValue::S(membership_gsi1pk(&m.group_id)),
    );
    item.insert(
        attr::GSI1SK.into(),
        AttributeValue::S(membership_gsi1sk(&m.user_id)),
    );
    item.insert(
        attr::ENTITY.into(),
        AttributeValue::S("GroupMembership".into()),
    );

    repo.client
        .put_item()
        .table_name(&repo.table)
        .set_item(Some(item))
        .send()
        .await
        .expect("membership written");
}
