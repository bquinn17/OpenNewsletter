mod common;

use domain::{CycleId, GroupId, NewsletterStatus, QuestionId, Timestamp, UserId};
use persistence::questions::{self, VoteTxError};
use pretty_assertions::assert_eq;

#[tokio::test]
async fn it_puts_and_lists_candidates() {
    let (_c, repo) = common::make_repo().await;
    let q1 = common::candidate("g1", "202606", "q1", "u1", 0);
    let q2 = common::candidate("g1", "202606", "q2", "u1", 0);
    questions::put_candidate(&repo, &q1).await.unwrap();
    questions::put_candidate(&repo, &q2).await.unwrap();

    let mut list = questions::list_candidates(&repo, &GroupId::new("g1"), &CycleId::new("202606"))
        .await
        .unwrap();
    list.sort_by(|a, b| a.question_id.as_str().cmp(b.question_id.as_str()));
    assert_eq!(list.len(), 2);
    assert_eq!(list[0], q1);
    assert_eq!(list[1], q2);
}

#[tokio::test]
async fn it_lists_my_votes_for_a_cycle() {
    let (_c, repo) = common::make_repo().await;
    let q1 = common::candidate("g1", "202606", "q1", "u1", 0);
    let q2 = common::candidate("g1", "202606", "q2", "u1", 0);
    questions::put_candidate(&repo, &q1).await.unwrap();
    questions::put_candidate(&repo, &q2).await.unwrap();

    let v1 = common::vote("u2", "g1", "202606", "q1");
    questions::cast_vote_tx(&repo, &v1, 1, 3).await.unwrap();

    let votes = questions::list_my_votes(
        &repo,
        &GroupId::new("g1"),
        &CycleId::new("202606"),
        &domain::UserId::new("u2"),
    )
    .await
    .unwrap();
    assert_eq!(votes.len(), 1);
    assert_eq!(votes[0].question_id, v1.question_id);
}

#[tokio::test]
async fn it_lists_locked_questions_for_a_cycle() {
    let (_c, repo) = common::make_repo().await;
    let lq1 = common::locked_question("g1", "202606", "q1", "u1");
    let lq2 = common::locked_question("g1", "202606", "q2", "u1");
    // Use promote_candidates_tx to write them with the newsletter.
    let mut nl = common::voting_newsletter("g1", "202606");
    nl.locked_question_ids = vec![lq1.question_id.clone(), lq2.question_id.clone()];
    nl.next_transition_at = Some(Timestamp::now());
    persistence::newsletters::write_status_transition(&repo, &nl)
        .await
        .unwrap();

    questions::promote_candidates_tx(&repo, &[lq1.clone(), lq2.clone()], &nl)
        .await
        .unwrap();

    let mut locked =
        questions::list_locked_questions(&repo, &GroupId::new("g1"), &CycleId::new("202606"))
            .await
            .unwrap();
    locked.sort_by(|a, b| a.question_id.as_str().cmp(b.question_id.as_str()));
    assert_eq!(locked.len(), 2);
    assert_eq!(locked[0].question_id, lq1.question_id);
    assert_eq!(locked[1].question_id, lq2.question_id);
}

#[tokio::test]
async fn cast_vote_tx_increments_vote_count_and_records_vote() {
    let (_c, repo) = common::make_repo().await;
    let q = common::candidate("g1", "202606", "q1", "u1", 0);
    questions::put_candidate(&repo, &q).await.unwrap();

    let v = common::vote("u2", "g1", "202606", "q1");
    questions::cast_vote_tx(&repo, &v, 1, 3).await.unwrap();

    let updated = questions::list_candidates(&repo, &GroupId::new("g1"), &CycleId::new("202606"))
        .await
        .unwrap();
    assert_eq!(updated.len(), 1);
    assert_eq!(updated[0].vote_count, 1);

    let votes = questions::list_my_votes(
        &repo,
        &GroupId::new("g1"),
        &CycleId::new("202606"),
        &domain::UserId::new("u2"),
    )
    .await
    .unwrap();
    assert_eq!(votes.len(), 1);
}

#[tokio::test]
async fn cast_vote_tx_fails_on_duplicate_vote() {
    let (_c, repo) = common::make_repo().await;
    let q = common::candidate("g1", "202606", "q1", "u1", 0);
    questions::put_candidate(&repo, &q).await.unwrap();

    let v = common::vote("u2", "g1", "202606", "q1");
    questions::cast_vote_tx(&repo, &v, 1, 3).await.unwrap();

    // Casting the same vote again must fail (put_vote condition: attribute_not_exists).
    let result = questions::cast_vote_tx(&repo, &v, 2, 3).await;
    assert!(matches!(result, Err(VoteTxError::VoteRow)), "{result:?}");
}

#[tokio::test]
async fn withdraw_vote_tx_decrements_count_and_removes_vote() {
    let (_c, repo) = common::make_repo().await;
    let q = common::candidate("g1", "202606", "q1", "u1", 0);
    questions::put_candidate(&repo, &q).await.unwrap();

    let v = common::vote("u2", "g1", "202606", "q1");
    questions::cast_vote_tx(&repo, &v, 1, 3).await.unwrap();
    questions::withdraw_vote_tx(&repo, &v, 0).await.unwrap();

    let updated = questions::list_candidates(&repo, &GroupId::new("g1"), &CycleId::new("202606"))
        .await
        .unwrap();
    assert_eq!(updated[0].vote_count, 0);

    let votes = questions::list_my_votes(
        &repo,
        &GroupId::new("g1"),
        &CycleId::new("202606"),
        &domain::UserId::new("u2"),
    )
    .await
    .unwrap();
    assert_eq!(votes.len(), 0);
}

#[tokio::test]
async fn promote_candidates_tx_creates_locked_questions_and_flips_status_to_open() {
    let (_c, repo) = common::make_repo().await;
    let mut nl = common::voting_newsletter("g1", "202606");
    persistence::newsletters::write_status_transition(&repo, &nl)
        .await
        .unwrap();

    let lq = common::locked_question("g1", "202606", "q1", "u1");
    nl.status = NewsletterStatus::Open;
    nl.locked_question_ids = vec![lq.question_id.clone()];
    let close_at: Timestamp = "2026-06-08T00:00:00Z".parse().unwrap();
    assert_ne!(nl.next_transition_at, Some(close_at));
    nl.next_transition_at = Some(close_at);
    questions::promote_candidates_tx(&repo, std::slice::from_ref(&lq), &nl)
        .await
        .unwrap();

    let locked =
        questions::list_locked_questions(&repo, &GroupId::new("g1"), &CycleId::new("202606"))
            .await
            .unwrap();
    assert_eq!(locked.len(), 1);

    let updated_nl = persistence::newsletters::get_newsletter(
        &repo,
        &GroupId::new("g1"),
        &CycleId::new("202606"),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(updated_nl.status, NewsletterStatus::Open);
    assert_eq!(
        updated_nl.next_transition_at,
        Some(close_at),
        "the open row carries its close time, not the voting cycle's open time"
    );
}

/// Promotion §4 #3: one `MemberStats.questions_asked` bump per distinct
/// non-anonymous suggester, counting how many of their questions were
/// promoted; an anonymous suggestion is excluded entirely.
#[tokio::test]
async fn promote_candidates_tx_bumps_questions_asked_excluding_anonymous() {
    let (_c, repo) = common::make_repo().await;
    let group_id = "g-promo-stats";
    let mut nl = common::voting_newsletter(group_id, "202606");
    persistence::newsletters::write_status_transition(&repo, &nl)
        .await
        .unwrap();

    // u1 suggests two promoted questions; u2's is anonymous and must not count.
    let mut lq1 = common::locked_question(group_id, "202606", "q1", "u1");
    let mut lq2 = common::locked_question(group_id, "202606", "q2", "u1");
    let mut lq3 = common::locked_question(group_id, "202606", "q3", "u2");
    lq1.question_id = QuestionId::new("q1");
    lq2.question_id = QuestionId::new("q2");
    lq3.question_id = QuestionId::new("q3");
    lq3.is_anonymous = true;

    nl.status = NewsletterStatus::Open;
    nl.locked_question_ids = vec![
        lq1.question_id.clone(),
        lq2.question_id.clone(),
        lq3.question_id.clone(),
    ];
    nl.next_transition_at = Some(Timestamp::now());
    questions::promote_candidates_tx(&repo, &[lq1, lq2, lq3], &nl)
        .await
        .unwrap();

    let stats = persistence::member_stats::list_stats_for_group(&repo, &GroupId::new(group_id))
        .await
        .unwrap();
    let u1_stats = stats
        .iter()
        .find(|s| s.user_id == UserId::new("u1"))
        .expect("u1 has a stats row");
    assert_eq!(u1_stats.questions_asked, 2);
    assert!(
        !stats.iter().any(|s| s.user_id == UserId::new("u2")),
        "the anonymous suggester must get no stats row at all"
    );
}

#[tokio::test]
async fn cast_vote_tx_enforces_the_cap_in_the_transaction() {
    let (_c, repo) = common::make_repo().await;
    for q in ["q1", "q2", "q3"] {
        questions::put_candidate(&repo, &common::candidate("gcap", "202606", q, "u1", 0))
            .await
            .unwrap();
    }

    // Called directly, so no handler pre-read stands in front of the cap.
    for q in ["q1", "q2"] {
        questions::cast_vote_tx(&repo, &common::vote("u2", "gcap", "202606", q), 1, 2)
            .await
            .unwrap();
    }
    let third =
        questions::cast_vote_tx(&repo, &common::vote("u2", "gcap", "202606", "q3"), 1, 2).await;
    assert!(matches!(third, Err(VoteTxError::Tally)), "{third:?}");

    // The failed vote left nothing behind, and the tally row isn't read as a vote.
    let mine = questions::list_my_votes(
        &repo,
        &GroupId::new("gcap"),
        &CycleId::new("202606"),
        &UserId::new("u2"),
    )
    .await
    .unwrap();
    assert_eq!(mine.len(), 2);

    // Withdrawing frees a slot.
    questions::withdraw_vote_tx(&repo, &common::vote("u2", "gcap", "202606", "q1"), 0)
        .await
        .unwrap();
    questions::cast_vote_tx(&repo, &common::vote("u2", "gcap", "202606", "q3"), 1, 2)
        .await
        .unwrap();
}

#[tokio::test]
async fn cast_vote_tx_reports_a_stale_vote_count_as_a_count_race() {
    let (_c, repo) = common::make_repo().await;
    questions::put_candidate(&repo, &common::candidate("grace", "202606", "q1", "u1", 0))
        .await
        .unwrap();
    questions::cast_vote_tx(&repo, &common::vote("u2", "grace", "202606", "q1"), 1, 3)
        .await
        .unwrap();

    // u3 read vote_count = 0 before u2's vote landed.
    let result =
        questions::cast_vote_tx(&repo, &common::vote("u3", "grace", "202606", "q1"), 1, 3).await;
    assert!(matches!(result, Err(VoteTxError::CountRace)), "{result:?}");
}

#[tokio::test]
async fn two_concurrent_votes_on_the_same_question_leave_exactly_one_winner() {
    let (_c, repo) = common::make_repo().await;
    questions::put_candidate(&repo, &common::candidate("gconc", "202606", "q1", "u1", 0))
        .await
        .unwrap();

    // Both voters read vote_count = 0 before either write landed, so both
    // compute the same next count.
    let vote2 = common::vote("u2", "gconc", "202606", "q1");
    let vote3 = common::vote("u3", "gconc", "202606", "q1");
    let (r1, r2) = tokio::join!(
        questions::cast_vote_tx(&repo, &vote2, 1, 3),
        questions::cast_vote_tx(&repo, &vote3, 1, 3),
    );

    assert_eq!(r1.is_ok() as u8 + r2.is_ok() as u8, 1, "{r1:?} / {r2:?}");
    let loser = r1.err().or(r2.err()).unwrap();
    assert!(matches!(loser, VoteTxError::CountRace), "{loser:?}");

    let candidate =
        questions::list_candidates(&repo, &GroupId::new("gconc"), &CycleId::new("202606"))
            .await
            .unwrap()
            .into_iter()
            .find(|c| c.question_id == QuestionId::new("q1"))
            .unwrap();
    assert_eq!(candidate.vote_count, 1, "only the winning vote landed");
}

#[tokio::test]
async fn two_concurrent_votes_by_the_same_voter_leave_exactly_one_under_the_cap() {
    let (_c, repo) = common::make_repo().await;
    for q in ["q1", "q2"] {
        questions::put_candidate(&repo, &common::candidate("gvcap", "202606", q, "u1", 0))
            .await
            .unwrap();
    }

    // votes_cap = 1: the voter's tally row is the transactional guard, so a
    // real race between two casts must leave exactly one standing, never two.
    let vote_q1 = common::vote("u2", "gvcap", "202606", "q1");
    let vote_q2 = common::vote("u2", "gvcap", "202606", "q2");
    let (r1, r2) = tokio::join!(
        questions::cast_vote_tx(&repo, &vote_q1, 1, 1),
        questions::cast_vote_tx(&repo, &vote_q2, 1, 1),
    );

    assert_eq!(r1.is_ok() as u8 + r2.is_ok() as u8, 1, "{r1:?} / {r2:?}");
    let loser = r1.err().or(r2.err()).unwrap();
    assert!(matches!(loser, VoteTxError::Tally), "{loser:?}");

    let mine = questions::list_my_votes(
        &repo,
        &GroupId::new("gvcap"),
        &CycleId::new("202606"),
        &UserId::new("u2"),
    )
    .await
    .unwrap();
    assert_eq!(mine.len(), 1, "only one vote under the cap");
}

#[tokio::test]
async fn delete_vote_if_present_releases_the_voters_slot() {
    let (_c, repo) = common::make_repo().await;
    for q in ["q1", "q2"] {
        questions::put_candidate(&repo, &common::candidate("gdel", "202606", q, "u1", 0))
            .await
            .unwrap();
    }
    questions::cast_vote_tx(&repo, &common::vote("u2", "gdel", "202606", "q1"), 1, 1)
        .await
        .unwrap();

    let (g, c, u) = (
        GroupId::new("gdel"),
        CycleId::new("202606"),
        UserId::new("u2"),
    );
    questions::delete_vote_if_present(&repo, &g, &c, &u, &QuestionId::new("q1"))
        .await
        .unwrap();
    // Absent vote: still a no-op, and the tally must not go negative.
    questions::delete_vote_if_present(&repo, &g, &c, &u, &QuestionId::new("q1"))
        .await
        .unwrap();

    // Cap is 1, so this only succeeds if the delete gave the slot back.
    questions::cast_vote_tx(&repo, &common::vote("u2", "gdel", "202606", "q2"), 1, 1)
        .await
        .unwrap();
}

/// The standing question (`docs/design/lifecycle.md` §5.2) has no submitter,
/// so it must never bump anyone's `MemberStats.questions_asked`, unlike a
/// promoted candidate.
#[tokio::test]
async fn promote_candidates_tx_never_bumps_questions_asked_for_the_standing_question() {
    let (_c, repo) = common::make_repo().await;
    let group_id = "g-standing-stats";
    let nl = common::voting_newsletter(group_id, "202606");
    persistence::newsletters::write_status_transition(&repo, &nl)
        .await
        .unwrap();

    let promoted = common::locked_question(group_id, "202606", "q1", "u1");
    let standing = common::standing_locked_question(group_id, "202606", "q-standing", 1);

    let mut opened = nl.clone();
    opened.status = NewsletterStatus::Open;
    opened.locked_question_ids = vec![promoted.question_id.clone(), standing.question_id.clone()];
    opened.next_transition_at = Some(Timestamp::now());
    questions::promote_candidates_tx(&repo, &[promoted, standing], &opened)
        .await
        .unwrap();

    let stats = persistence::member_stats::list_stats_for_group(&repo, &GroupId::new(group_id))
        .await
        .unwrap();
    assert_eq!(
        stats.len(),
        1,
        "only u1's promoted candidate bumps a stats row"
    );
    let u1_stats = &stats[0];
    assert_eq!(u1_stats.user_id, UserId::new("u1"));
    assert_eq!(u1_stats.questions_asked, 1);
}

/// Rows written before `anonymousVotes` existed have no attribute and read as
/// `true`: those votes were cast under the totals-only promise.
#[tokio::test]
async fn rows_without_anonymous_votes_read_as_anonymous() {
    use aws_sdk_dynamodb::types::AttributeValue;
    use persistence::keys::{attr, candidate_pk, candidate_sk, locked_pk, locked_sk};

    let (_c, repo) = common::make_repo().await;
    let gid = GroupId::new("gleg");
    let cycle = CycleId::new("202606");

    let mut candidate = common::candidate("gleg", "202606", "q1", "u1", 0);
    candidate.anonymous_votes = false;
    questions::put_candidate(&repo, &candidate).await.unwrap();
    let mut locked = common::locked_question("gleg", "202606", "q2", "u1");
    locked.anonymous_votes = false;

    // Rewrite both rows without the attribute, as an old row would be.
    let mut item: std::collections::HashMap<String, AttributeValue> =
        serde_dynamo::to_item(&candidate).unwrap();
    item.remove("anonymous_votes");
    item.insert(
        attr::PK.into(),
        AttributeValue::S(candidate_pk(&gid, &cycle)),
    );
    item.insert(
        attr::SK.into(),
        AttributeValue::S(candidate_sk(&candidate.question_id)),
    );
    let mut locked_item: std::collections::HashMap<String, AttributeValue> =
        serde_dynamo::to_item(&locked).unwrap();
    locked_item.remove("anonymous_votes");
    locked_item.insert(attr::PK.into(), AttributeValue::S(locked_pk(&gid, &cycle)));
    locked_item.insert(
        attr::SK.into(),
        AttributeValue::S(locked_sk(&locked.question_id)),
    );
    for it in [item, locked_item] {
        repo.client
            .put_item()
            .table_name(&repo.table)
            .set_item(Some(it))
            .send()
            .await
            .unwrap();
    }

    let read = questions::list_candidates(&repo, &gid, &cycle)
        .await
        .unwrap();
    assert!(read[0].anonymous_votes);
    let read = questions::list_locked_questions(&repo, &gid, &cycle)
        .await
        .unwrap();
    assert!(read[0].anonymous_votes);
}
