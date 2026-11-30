//! Candidate questions, candidate votes, locked questions.
//! AP10, AP12, AP13 plus transactions §4 #1, #2, #3. AP11 has no reader
//! (`docs/design/data-model.md` §2.6).

use crate::error::{self, RepoError};
use crate::keys::{
    attr, candidate_gsi1pk, candidate_gsi1sk, candidate_pk, candidate_sk, candidate_vote_pk,
    candidate_vote_sk, group_pk, locked_pk, locked_sk, newsletter_gsi2pk, newsletter_gsi2sk,
    newsletter_gsi2sk_sentinel, newsletter_sk, CANDIDATE_VOTE_SK_PREFIX, VOTER_TALLY_SK,
};
use crate::member_stats;
use crate::query::query_all;
use crate::repo::Repo;
use aws_sdk_dynamodb::error::SdkError;
use aws_sdk_dynamodb::operation::transact_write_items::TransactWriteItemsError;
use aws_sdk_dynamodb::types::{AttributeValue, Delete, Put, TransactWriteItem, Update};
use domain::{
    CandidateQuestion, CandidateVote, CycleId, GroupId, LockedQuestion, Newsletter,
    NewsletterStatus, QuestionId, UserId,
};
use serde_dynamo::{from_item, to_attribute_value, to_item};
use std::collections::HashMap;

/// AP10 — list candidate questions for the next cycle. Follows
/// `LastEvaluatedKey`, so a pool past one 1 MB page is never silently cut.
pub async fn list_candidates(
    repo: &Repo,
    group_id: &GroupId,
    next_cycle_id: &CycleId,
) -> Result<Vec<CandidateQuestion>, RepoError> {
    query_candidate_items(repo, group_id, next_cycle_id)
        .await?
        .into_iter()
        .map(|item| Ok(from_item::<_, CandidateQuestion>(item)?))
        .collect()
}

/// A candidate row that wouldn't deserialize, identified by its sort key.
#[derive(Debug)]
pub struct UnreadableCandidate {
    pub sk: String,
    pub error: String,
}

/// [`list_candidates`] for promotion: a row that doesn't deserialize comes
/// back in the second list instead of failing the whole listing, so one
/// corrupt candidate can't hold the group's cycle in `voting` forever
/// (`docs/design/lifecycle.md` §5.2).
pub async fn list_candidates_lenient(
    repo: &Repo,
    group_id: &GroupId,
    next_cycle_id: &CycleId,
) -> Result<(Vec<CandidateQuestion>, Vec<UnreadableCandidate>), RepoError> {
    let mut candidates = Vec::new();
    let mut unreadable = Vec::new();
    for item in query_candidate_items(repo, group_id, next_cycle_id).await? {
        let sk = match item.get(attr::SK) {
            Some(AttributeValue::S(sk)) => sk.clone(),
            _ => String::new(),
        };
        match from_item::<_, CandidateQuestion>(item) {
            Ok(candidate) => candidates.push(candidate),
            Err(e) => unreadable.push(UnreadableCandidate {
                sk,
                error: e.to_string(),
            }),
        }
    }
    Ok((candidates, unreadable))
}

async fn query_candidate_items(
    repo: &Repo,
    group_id: &GroupId,
    next_cycle_id: &CycleId,
) -> Result<Vec<HashMap<String, AttributeValue>>, RepoError> {
    let request = repo
        .client
        .query()
        .table_name(&repo.table)
        .key_condition_expression("#pk = :pk AND begins_with(#sk, :prefix)")
        .expression_attribute_names("#pk", attr::PK)
        .expression_attribute_names("#sk", attr::SK)
        .expression_attribute_values(
            ":pk",
            AttributeValue::S(candidate_pk(group_id, next_cycle_id)),
        )
        .expression_attribute_values(":prefix", AttributeValue::S("QC#".into()));
    query_all(request).await
}

/// AP12 — list a voter's votes for one cycle.
pub async fn list_my_votes(
    repo: &Repo,
    group_id: &GroupId,
    next_cycle_id: &CycleId,
    user_id: &UserId,
) -> Result<Vec<CandidateVote>, RepoError> {
    let request = repo
        .client
        .query()
        .table_name(&repo.table)
        .key_condition_expression("#pk = :pk AND begins_with(#sk, :vote)")
        .expression_attribute_names("#pk", attr::PK)
        .expression_attribute_names("#sk", attr::SK)
        .expression_attribute_values(
            ":pk",
            AttributeValue::S(candidate_vote_pk(group_id, next_cycle_id, user_id)),
        )
        .expression_attribute_values(
            ":vote",
            AttributeValue::S(CANDIDATE_VOTE_SK_PREFIX.to_owned()),
        );
    query_all(request)
        .await?
        .into_iter()
        .map(|i| from_item::<_, CandidateVote>(i).map_err(RepoError::from))
        .collect()
}

/// AP13 — list locked questions for a published/open newsletter.
pub async fn list_locked_questions(
    repo: &Repo,
    group_id: &GroupId,
    cycle_id: &CycleId,
) -> Result<Vec<LockedQuestion>, RepoError> {
    let request = repo
        .client
        .query()
        .table_name(&repo.table)
        .key_condition_expression("#pk = :pk AND begins_with(#sk, :prefix)")
        .expression_attribute_names("#pk", attr::PK)
        .expression_attribute_names("#sk", attr::SK)
        .expression_attribute_values(":pk", AttributeValue::S(locked_pk(group_id, cycle_id)))
        .expression_attribute_values(":prefix", AttributeValue::S("Q#".into()));
    query_all(request)
        .await?
        .into_iter()
        .map(|i| from_item::<_, LockedQuestion>(i).map_err(RepoError::from))
        .collect()
}

/// Single-item fetch of one locked question, for handlers that already know
/// which question they need (e.g. validating a response save) and don't need
/// the whole newsletter's question list.
pub async fn get_locked_question(
    repo: &Repo,
    group_id: &GroupId,
    cycle_id: &CycleId,
    question_id: &QuestionId,
) -> Result<Option<LockedQuestion>, RepoError> {
    let resp = repo
        .client
        .get_item()
        .table_name(&repo.table)
        .key(attr::PK, AttributeValue::S(locked_pk(group_id, cycle_id)))
        .key(attr::SK, AttributeValue::S(locked_sk(question_id)))
        .send()
        .await?;
    match resp.item {
        Some(item) => Ok(Some(from_item(item)?)),
        None => Ok(None),
    }
}

/// Batched fetch of locked questions addressed by `(cycle_id, question_id)`
/// pairs, all within one group — used to hydrate `questionPrompt` for the
/// leaderboard's top answers (`docs/design/api.md` §4.4), which can span many
/// cycles. Missing questions (e.g. one an archival prune has since removed)
/// are absent from the result rather than an error. `refs` may repeat a pair
/// (several top answers to one question); each is fetched once, since
/// `BatchGetItem` rejects a request that names the same key twice.
pub async fn get_locked_questions_batch(
    repo: &Repo,
    group_id: &GroupId,
    refs: &[(CycleId, QuestionId)],
) -> Result<HashMap<(CycleId, QuestionId), LockedQuestion>, RepoError> {
    if refs.is_empty() {
        return Ok(HashMap::new());
    }
    let unique: std::collections::HashSet<&(CycleId, QuestionId)> = refs.iter().collect();
    let keys = unique
        .into_iter()
        .map(|(cycle_id, question_id)| {
            HashMap::from([
                (
                    attr::PK.to_owned(),
                    AttributeValue::S(locked_pk(group_id, cycle_id)),
                ),
                (
                    attr::SK.to_owned(),
                    AttributeValue::S(locked_sk(question_id)),
                ),
            ])
        })
        .collect();

    let mut out = HashMap::with_capacity(refs.len());
    for item in crate::batch::batch_get_items(repo, keys).await? {
        let q: LockedQuestion = from_item(item)?;
        out.insert((q.cycle_id.clone(), q.question_id.clone()), q);
    }
    Ok(out)
}

pub async fn put_candidate(repo: &Repo, q: &CandidateQuestion) -> Result<(), RepoError> {
    let mut item: std::collections::HashMap<String, AttributeValue> = to_item(q)?;
    item.insert(
        attr::PK.into(),
        AttributeValue::S(candidate_pk(&q.group_id, &q.next_cycle_id)),
    );
    item.insert(
        attr::SK.into(),
        AttributeValue::S(candidate_sk(&q.question_id)),
    );
    item.insert(
        attr::GSI1PK.into(),
        AttributeValue::S(candidate_gsi1pk(&q.group_id, &q.next_cycle_id)),
    );
    item.insert(
        attr::GSI1SK.into(),
        AttributeValue::S(candidate_gsi1sk(q.vote_count, &q.question_id)),
    );
    item.insert(
        attr::ENTITY.into(),
        AttributeValue::S("CandidateQuestion".into()),
    );

    repo.client
        .put_item()
        .table_name(&repo.table)
        .set_item(Some(item))
        .send()
        .await?;
    Ok(())
}

/// Single-item fetch, for handlers that already know the candidate's cycle
/// (e.g. resolving a vote or an admin delete) and don't need the whole pool.
pub async fn get_candidate(
    repo: &Repo,
    group_id: &GroupId,
    next_cycle_id: &CycleId,
    question_id: &QuestionId,
) -> Result<Option<CandidateQuestion>, RepoError> {
    let resp = repo
        .client
        .get_item()
        .table_name(&repo.table)
        .key(
            attr::PK,
            AttributeValue::S(candidate_pk(group_id, next_cycle_id)),
        )
        .key(attr::SK, AttributeValue::S(candidate_sk(question_id)))
        .send()
        .await?;
    match resp.item {
        Some(item) => Ok(Some(from_item(item)?)),
        None => Ok(None),
    }
}

/// Cascading part of admin candidate deletion (`docs/design/api.md` §6.5).
/// `docs/design/data-model.md` has no access pattern for "list voters of
/// question X" — `CandidateVote` is keyed by voter, not by question — so
/// callers delete speculatively for every group member (bounded by
/// `memberSoftCap`) rather than scanning the table. Deleting an absent item is
/// a harmless no-op.
pub async fn delete_vote_if_present(
    repo: &Repo,
    group_id: &GroupId,
    cycle_id: &CycleId,
    voter_user_id: &UserId,
    question_id: &QuestionId,
) -> Result<(), RepoError> {
    // The vote and the voter's tally move together, so deleting a vote hands
    // the voter their slot back.
    let delete = vote_delete(repo, group_id, cycle_id, voter_user_id, question_id)?;
    let tally = tally_update(
        repo,
        group_id,
        cycle_id,
        voter_user_id,
        TallyChange::Release,
    )?;
    let result = repo
        .client
        .transact_write_items()
        .transact_items(TransactWriteItem::builder().delete(delete).build())
        .transact_items(TransactWriteItem::builder().update(tally).build())
        .send()
        .await;
    match result.map_err(|e| classify_vote_tx_error(e, [VoteTxError::VoteRow, VoteTxError::Tally]))
    {
        Ok(_) | Err(VoteTxError::VoteRow) => Ok(()),
        Err(VoteTxError::Repo(e)) => Err(e),
        Err(other) => Err(RepoError::TransactionCancelled(format!("{other:?}"))),
    }
}

/// Deletes a candidate, conditioned on its `vote_count` still being
/// `expected_vote_count` (`docs/design/api.md` §6.5). The vote cascade doesn't
/// change `vote_count`, so a mismatch means a vote was cast (or withdrawn)
/// since the caller read it; that, or the row already being gone, is
/// `RepoError::ConditionalCheckFailed`.
pub async fn delete_candidate(
    repo: &Repo,
    group_id: &GroupId,
    next_cycle_id: &CycleId,
    question_id: &QuestionId,
    expected_vote_count: u32,
) -> Result<(), RepoError> {
    repo.client
        .delete_item()
        .table_name(&repo.table)
        .key(
            attr::PK,
            AttributeValue::S(candidate_pk(group_id, next_cycle_id)),
        )
        .key(attr::SK, AttributeValue::S(candidate_sk(question_id)))
        .condition_expression("vote_count = :n")
        .expression_attribute_values(":n", AttributeValue::N(expected_vote_count.to_string()))
        .send()
        .await
        .map_err(error::from_delete_item_error)?;
    Ok(())
}

/// Why a vote transaction (§4 #1, #2) was cancelled, by which item's condition
/// failed. Callers turn each into a distinct API outcome.
#[derive(Debug)]
pub enum VoteTxError {
    /// The `CandidateVote` row: already present on cast, already gone on
    /// withdraw. A concurrent duplicate request won, so callers treat this as
    /// idempotent success.
    VoteRow,
    /// The candidate's `vote_count` changed since it was read, or the
    /// transaction conflicted with another. Retry against a fresh read.
    CountRace,
    /// The voter's tally: at `votesPerUserPerCycle` on cast (`VOTE_CAP_REACHED`),
    /// already zero on withdraw.
    Tally,
    Repo(RepoError),
}

/// Transaction §4 #1 — cast a vote.
///
/// - Put `CandidateVote` (must not already exist)
/// - Update `CandidateQuestion`: `vote_count += 1` and refresh the GSI1 sort key
/// - Update the voter's `VoterTally`: `votes_cast += 1`, conditioned on
///   `votes_cast < votes_cap`. This is the cap check `docs/design/data-model.md` §4 #1 requires; a
///   pre-read alone lets concurrent votes on different candidates exceed it.
pub async fn cast_vote_tx(
    repo: &Repo,
    vote: &CandidateVote,
    new_vote_count: u32,
    votes_cap: u32,
) -> Result<(), VoteTxError> {
    let mut vote_item: std::collections::HashMap<String, AttributeValue> =
        to_item(vote).map_err(|e| VoteTxError::Repo(e.into()))?;
    vote_item.insert(
        attr::PK.into(),
        AttributeValue::S(candidate_vote_pk(
            &vote.group_id,
            &vote.cycle_id,
            &vote.user_id,
        )),
    );
    vote_item.insert(
        attr::SK.into(),
        AttributeValue::S(candidate_vote_sk(&vote.question_id)),
    );
    vote_item.insert(
        attr::ENTITY.into(),
        AttributeValue::S("CandidateVote".into()),
    );

    let put_vote = Put::builder()
        .table_name(&repo.table)
        .set_item(Some(vote_item))
        .condition_expression("attribute_not_exists(#sk)")
        .expression_attribute_names("#sk", attr::SK)
        .build()
        .map_err(|e| VoteTxError::Repo(RepoError::Dynamo(format!("{e:?}"))))?;
    let bump = count_update(repo, vote, new_vote_count, 1).map_err(VoteTxError::Repo)?;
    let tally = tally_update(
        repo,
        &vote.group_id,
        &vote.cycle_id,
        &vote.user_id,
        TallyChange::Take { cap: votes_cap },
    )
    .map_err(VoteTxError::Repo)?;

    repo.client
        .transact_write_items()
        .transact_items(TransactWriteItem::builder().put(put_vote).build())
        .transact_items(TransactWriteItem::builder().update(bump).build())
        .transact_items(TransactWriteItem::builder().update(tally).build())
        .send()
        .await
        .map_err(|e| {
            classify_vote_tx_error(
                e,
                [
                    VoteTxError::VoteRow,
                    VoteTxError::CountRace,
                    VoteTxError::Tally,
                ],
            )
        })?;
    Ok(())
}

/// Transaction §4 #2 — withdraw a vote: delete the `CandidateVote`, decrement
/// the candidate's `vote_count`, and give the voter's tally slot back.
pub async fn withdraw_vote_tx(
    repo: &Repo,
    vote: &CandidateVote,
    new_vote_count: u32,
) -> Result<(), VoteTxError> {
    let delete = vote_delete(
        repo,
        &vote.group_id,
        &vote.cycle_id,
        &vote.user_id,
        &vote.question_id,
    )
    .map_err(VoteTxError::Repo)?;
    let dec = count_update(repo, vote, new_vote_count, -1).map_err(VoteTxError::Repo)?;
    let tally = tally_update(
        repo,
        &vote.group_id,
        &vote.cycle_id,
        &vote.user_id,
        TallyChange::Release,
    )
    .map_err(VoteTxError::Repo)?;

    repo.client
        .transact_write_items()
        .transact_items(TransactWriteItem::builder().delete(delete).build())
        .transact_items(TransactWriteItem::builder().update(dec).build())
        .transact_items(TransactWriteItem::builder().update(tally).build())
        .send()
        .await
        .map_err(|e| {
            classify_vote_tx_error(
                e,
                [
                    VoteTxError::VoteRow,
                    VoteTxError::CountRace,
                    VoteTxError::Tally,
                ],
            )
        })?;
    Ok(())
}

/// `Delete` of one `CandidateVote`, conditioned on it existing.
fn vote_delete(
    repo: &Repo,
    group_id: &GroupId,
    cycle_id: &CycleId,
    voter_user_id: &UserId,
    question_id: &QuestionId,
) -> Result<Delete, RepoError> {
    Delete::builder()
        .table_name(&repo.table)
        .key(
            attr::PK,
            AttributeValue::S(candidate_vote_pk(group_id, cycle_id, voter_user_id)),
        )
        .key(attr::SK, AttributeValue::S(candidate_vote_sk(question_id)))
        .condition_expression("attribute_exists(#sk)")
        .expression_attribute_names("#sk", attr::SK)
        .build()
        .map_err(|e| RepoError::Dynamo(format!("{e:?}")))
}

/// Optimistic `vote_count` change on the candidate: `delta` is +1 or -1 and
/// `new_vote_count` the expected result, so the condition is the prior value.
fn count_update(
    repo: &Repo,
    vote: &CandidateVote,
    new_vote_count: u32,
    delta: i64,
) -> Result<Update, RepoError> {
    let prev = i64::from(new_vote_count) - delta;
    Update::builder()
        .table_name(&repo.table)
        .key(
            attr::PK,
            AttributeValue::S(candidate_pk(&vote.group_id, &vote.cycle_id)),
        )
        .key(attr::SK, AttributeValue::S(candidate_sk(&vote.question_id)))
        .update_expression("SET vote_count = vote_count + :delta, #g1sk = :sk")
        .condition_expression("vote_count = :prev")
        .expression_attribute_names("#g1sk", attr::GSI1SK)
        .expression_attribute_values(":delta", AttributeValue::N(delta.to_string()))
        .expression_attribute_values(":prev", AttributeValue::N(prev.to_string()))
        .expression_attribute_values(
            ":sk",
            AttributeValue::S(candidate_gsi1sk(new_vote_count, &vote.question_id)),
        )
        .build()
        .map_err(|e| RepoError::Dynamo(format!("{e:?}")))
}

enum TallyChange {
    /// Use one of the voter's `cap` votes.
    Take { cap: u32 },
    /// Give one back.
    Release,
}

/// `Update` of the voter's `VoterTally` row (created on first vote).
fn tally_update(
    repo: &Repo,
    group_id: &GroupId,
    cycle_id: &CycleId,
    voter_user_id: &UserId,
    change: TallyChange,
) -> Result<Update, RepoError> {
    let builder = Update::builder()
        .table_name(&repo.table)
        .key(
            attr::PK,
            AttributeValue::S(candidate_vote_pk(group_id, cycle_id, voter_user_id)),
        )
        .key(attr::SK, AttributeValue::S(VOTER_TALLY_SK.to_owned()))
        .expression_attribute_names("#entity", attr::ENTITY)
        .expression_attribute_values(":entity", AttributeValue::S("VoterTally".into()));
    let builder = match change {
        TallyChange::Take { cap } => builder
            .update_expression("SET #entity = :entity ADD votes_cast :one")
            .condition_expression("attribute_not_exists(votes_cast) OR votes_cast < :cap")
            .expression_attribute_values(":one", AttributeValue::N("1".into()))
            .expression_attribute_values(":cap", AttributeValue::N(cap.to_string())),
        TallyChange::Release => builder
            .update_expression("SET #entity = :entity ADD votes_cast :minus_one")
            .condition_expression("votes_cast > :zero")
            .expression_attribute_values(":minus_one", AttributeValue::N("-1".into()))
            .expression_attribute_values(":zero", AttributeValue::N("0".into())),
    };
    builder
        .build()
        .map_err(|e| RepoError::Dynamo(format!("{e:?}")))
}

/// Map a vote transaction's failure to the item whose condition failed.
/// `labels[i]` names the outcome for transact item `i`; a transaction
/// conflict with a concurrent writer counts as a retryable [`VoteTxError::CountRace`].
fn classify_vote_tx_error<R: std::fmt::Debug, const N: usize>(
    err: SdkError<TransactWriteItemsError, R>,
    labels: [VoteTxError; N],
) -> VoteTxError {
    error::classify_transact_write_error(err, labels, VoteTxError::CountRace, VoteTxError::Repo)
}

// `questionsPerCycle` is capped at `MAX_QUESTIONS_PER_CYCLE` (20), so a
// promotion transaction (locked-question puts + at most one `MemberStats`
// update per distinct non-anonymous suggester + 1 standing-question put + 1
// status-flip update) never comes close to TransactWriteItems' 100-item
// limit: at most 2 * MAX_QUESTIONS_PER_CYCLE + 2 = 42 items. If that config bound ever grows
// past this, `promote_candidates_tx`'s own item-count guard below still
// catches it at runtime — this assertion just makes the invariant visible at
// compile time.
const _: () = assert!(
    shared::config::MAX_QUESTIONS_PER_CYCLE < 50,
    "promote_candidates_tx's TransactWriteItems must stay under DynamoDB's 100-item cap"
);

/// Transaction §4 #3 — promote candidates into locked questions, bump each
/// non-anonymous suggester's `questions_asked` (§2.17), and flip the
/// newsletter status `voting → open`.
///
/// Returns `Err(RepoError::TransactionCancelled)` when the flip lost a race
/// against another tick — the caller should log that at INFO and move on
/// rather than treating it as a failure (`docs/design/lifecycle.md` §8).
/// A plain `TransactionConflict` is retried, up to [`PROMOTION_ATTEMPTS`] in
/// all, and then returned as `Err(RepoError::TransactionConflict)`: the
/// newsletter is still `voting`, so the next tick promotes it.
pub async fn promote_candidates_tx(
    repo: &Repo,
    locked: &[LockedQuestion],
    newsletter: &Newsletter,
) -> Result<(), RepoError> {
    // One `MemberStats` update per distinct non-anonymous suggester, counting
    // how many of their questions were promoted — never more than one update
    // per suggester, since a transaction can't touch the same item twice
    // (`docs/design/data-model.md` §4 #3).
    let mut questions_asked: HashMap<&UserId, i64> = HashMap::new();
    for q in locked.iter().filter(|q| !q.is_anonymous) {
        if let Some(submitter) = &q.submitted_by {
            *questions_asked.entry(submitter).or_insert(0) += 1;
        }
    }

    if locked.len() + questions_asked.len() + 1 > 99 {
        return Err(RepoError::Dynamo("transact_write_items cap is 100".into()));
    }

    let mut items: Vec<TransactWriteItem> =
        Vec::with_capacity(locked.len() + questions_asked.len() + 1);

    for q in locked {
        let mut item: std::collections::HashMap<String, AttributeValue> = to_item(q)?;
        item.insert(
            attr::PK.into(),
            AttributeValue::S(locked_pk(&q.group_id, &q.cycle_id)),
        );
        item.insert(
            attr::SK.into(),
            AttributeValue::S(locked_sk(&q.question_id)),
        );
        item.insert(
            attr::ENTITY.into(),
            AttributeValue::S("LockedQuestion".into()),
        );
        let put = Put::builder()
            .table_name(&repo.table)
            .set_item(Some(item))
            .build()
            .map_err(|e| RepoError::Dynamo(format!("{e:?}")))?;
        items.push(TransactWriteItem::builder().put(put).build());
    }

    for (suggester, count) in questions_asked {
        let bump = member_stats::add_update(
            repo,
            &newsletter.group_id,
            suggester,
            "questions_asked",
            count,
        )?;
        items.push(TransactWriteItem::builder().update(bump).build());
    }

    let ids_av: Vec<AttributeValue> = newsletter
        .locked_question_ids
        .iter()
        .map(|id| AttributeValue::S(id.to_string()))
        .collect();
    let gsi2sk = match newsletter.next_transition_at {
        Some(d) => newsletter_gsi2sk(d, &newsletter.group_id, &newsletter.cycle_id),
        None => newsletter_gsi2sk_sentinel(&newsletter.group_id, &newsletter.cycle_id),
    };
    // `next_transition_at` moves with `gsi2sk`, so the row never carries the
    // voting cycle's old open time once it's `open`.
    let (update_expression, next_at) = match newsletter.next_transition_at {
        Some(d) => (
            "SET #s = :open, locked_question_ids = :ids, #g2pk = :g2pk, #g2sk = :g2sk, \
             next_transition_at = :next",
            Some(to_attribute_value(d)?),
        ),
        None => (
            "SET #s = :open, locked_question_ids = :ids, #g2pk = :g2pk, #g2sk = :g2sk \
             REMOVE next_transition_at",
            None,
        ),
    };

    let mut flip = Update::builder()
        .table_name(&repo.table)
        .key(attr::PK, AttributeValue::S(group_pk(&newsletter.group_id)))
        .key(
            attr::SK,
            AttributeValue::S(newsletter_sk(&newsletter.cycle_id)),
        )
        .update_expression(update_expression)
        .condition_expression("#s = :voting")
        .expression_attribute_names("#s", "status")
        .expression_attribute_names("#g2pk", attr::GSI2PK)
        .expression_attribute_names("#g2sk", attr::GSI2SK)
        .expression_attribute_values(":voting", AttributeValue::S("voting".into()))
        .expression_attribute_values(":open", AttributeValue::S("open".into()))
        .expression_attribute_values(":ids", AttributeValue::L(ids_av))
        .expression_attribute_values(
            ":g2pk",
            AttributeValue::S(newsletter_gsi2pk(NewsletterStatus::Open)),
        )
        .expression_attribute_values(":g2sk", AttributeValue::S(gsi2sk));
    if let Some(next_at) = next_at {
        flip = flip.expression_attribute_values(":next", next_at);
    }
    let flip = flip
        .build()
        .map_err(|e| RepoError::Dynamo(format!("{e:?}")))?;

    // First, so its condition — the only one in the transaction — is item 0.
    items.insert(0, TransactWriteItem::builder().update(flip).build());

    for attempt in 1..=PROMOTION_ATTEMPTS {
        let sent = repo
            .client
            .transact_write_items()
            .set_transact_items(Some(items.clone()))
            .send()
            .await;
        let Err(err) = sent else {
            return Ok(());
        };
        let outcome = error::classify_transact_write_error(
            err,
            [PromotionTx::LostRace],
            PromotionTx::Conflict,
            PromotionTx::Repo,
        );
        match outcome {
            PromotionTx::Conflict if attempt < PROMOTION_ATTEMPTS => {}
            PromotionTx::Conflict => {
                return Err(RepoError::TransactionConflict(format!(
                    "promotion, after {PROMOTION_ATTEMPTS} attempts"
                )))
            }
            PromotionTx::LostRace => {
                return Err(RepoError::TransactionCancelled(
                    "newsletter is no longer in voting".into(),
                ))
            }
            PromotionTx::Repo(e) => return Err(e),
        }
    }
    unreachable!("the loop above always returns within PROMOTION_ATTEMPTS attempts")
}

/// Total tries [`promote_candidates_tx`] makes when its transaction keeps
/// conflicting with concurrent writes, such as a suggester's reaction landing
/// on their `MemberStats` row. After that the next tick tries again.
const PROMOTION_ATTEMPTS: u32 = 3;

/// [`promote_candidates_tx`]'s reading of its transaction's cancellation reasons.
enum PromotionTx {
    /// The flip's `status = voting` condition failed: another tick promoted.
    LostRace,
    Conflict,
    Repo(RepoError),
}
