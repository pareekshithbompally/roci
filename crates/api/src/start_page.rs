//! The new chat page's cards: the few things worth doing now, picked from the Overview in one fixed order.

use roci_core::meetings::records::has_meetings;
use roci_core::meetings::todos::TodoWithReminder;
use roci_core::routines::runs::Run;
use roci_core::routines::{RoutineId, find_idle_morning_plan};

use crate::{ApiResult, Backend, CalendarReach, Overview, UpcomingEvent};

/// Most cards shown at once.
const MAX_CARDS: usize = 3;

/// What the new chat page suggests.
#[derive(Debug, Default)]
pub struct StartPage {
    /// The most worth doing first; empty when there is nothing, or the user hid them.
    pub cards: Vec<StartCard>,
    /// When a meeting's offer opens or closes, or one ends: read the cards again then.
    pub next_change_at: Option<i64>,
}

/// One suggestion: something the user made, scheduled or asked for, or a first step in a new app.
#[derive(Debug)]
pub enum StartCard {
    Meeting(Box<UpcomingEvent>),
    /// A routine's result with something to approve.
    Approval(Box<Run>),
    /// A routine's result not opened yet.
    Result(Box<Run>),
    /// Due today.
    Todo(Box<TodoWithReminder>),
    FirstRecording,
    ConnectCalendar,
    /// The app's own Morning Plan, still off.
    MorningPlan(RoutineId),
}

/// What the cards are picked from.
struct Facts {
    overview: Overview,
    has_meetings: bool,
    morning_plan: Option<RoutineId>,
}

/// Offers a card when the facts call for one.
type Source = fn(&Facts) -> Option<StartCard>;

/// Every source, the most worth doing first: a new kind of card is one more line here.
const SOURCES: [Source; 8] = [
    offer_meeting_today,
    offer_approval,
    offer_result,
    offer_due_todo,
    offer_later_meeting,
    offer_first_recording,
    offer_calendar,
    offer_morning_plan,
];

impl Backend {
    /// The new chat page's cards; nothing is read for them once the user hid them.
    pub async fn get_start_page(&self) -> ApiResult<StartPage> {
        if self.get_general().await?.hide_start_cards {
            return Ok(StartPage::default());
        }
        let overview = self.get_overview().await?;
        let (has_meetings, morning_plan) = self
            .store()
            .read_blocking(|conn| Ok((has_meetings(conn)?, find_idle_morning_plan(conn)?)))
            .await?;
        let next_change_at = overview.next_change_at;
        let facts = Facts {
            overview,
            has_meetings,
            morning_plan,
        };
        Ok(StartPage {
            cards: pick_cards(&facts),
            next_change_at,
        })
    }
}

fn pick_cards(facts: &Facts) -> Vec<StartCard> {
    SOURCES
        .iter()
        .filter_map(|offer| offer(facts))
        .take(MAX_CARDS)
        .collect()
}

fn offer_meeting_today(facts: &Facts) -> Option<StartCard> {
    offer_meeting(facts, true)
}

fn offer_later_meeting(facts: &Facts) -> Option<StartCard> {
    offer_meeting(facts, false)
}

/// The next meeting, when it is today or not as asked.
fn offer_meeting(facts: &Facts, today: bool) -> Option<StartCard> {
    let next = facts.overview.next.as_ref().filter(|next| next.is_today == today)?;
    Some(StartCard::Meeting(Box::new(next.meeting.clone())))
}

fn offer_approval(facts: &Facts) -> Option<StartCard> {
    let run = facts.overview.to_approve.first()?;
    Some(StartCard::Approval(Box::new(run.clone())))
}

fn offer_result(facts: &Facts) -> Option<StartCard> {
    let run = facts.overview.new_results.first()?;
    Some(StartCard::Result(Box::new(run.clone())))
}

fn offer_due_todo(facts: &Facts) -> Option<StartCard> {
    let todo = facts.overview.lists.due_today.first()?;
    Some(StartCard::Todo(Box::new(todo.clone())))
}

/// The first steps show only until the first meeting is recorded.
fn offer_first_recording(facts: &Facts) -> Option<StartCard> {
    (!facts.has_meetings).then_some(StartCard::FirstRecording)
}

fn offer_calendar(facts: &Facts) -> Option<StartCard> {
    let is_off = facts.overview.calendar == CalendarReach::Off;
    (!facts.has_meetings && is_off).then_some(StartCard::ConnectCalendar)
}

fn offer_morning_plan(facts: &Facts) -> Option<StartCard> {
    let id = facts.morning_plan.clone().filter(|_| !facts.has_meetings)?;
    Some(StartCard::MorningPlan(id))
}

#[cfg(test)]
mod tests {
    use roci_core::settings::general::GeneralChange;

    use super::*;
    use crate::testing::start_test_backend;

    // T2: a new user's page is empty, or the first steps come in the wrong order.
    #[tokio::test]
    async fn a_new_app_offers_its_first_steps_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        let cards = backend.get_start_page().await.unwrap().cards;
        assert!(
            matches!(
                cards.as_slice(),
                [
                    StartCard::FirstRecording,
                    StartCard::ConnectCalendar,
                    StartCard::MorningPlan(_)
                ]
            ),
            "{cards:?}"
        );
    }

    // T1: the switch is off and the cards still show.
    #[tokio::test]
    async fn hidden_cards_leave_the_page_plain() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        backend
            .update_general(GeneralChange::SetHideStartCards(true))
            .await
            .unwrap();
        assert!(backend.get_start_page().await.unwrap().cards.is_empty());
    }
}
