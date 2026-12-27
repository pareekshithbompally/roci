//! From the backend's start page types to the wire's.

use crate::*;

impl From<roci_api::StartPage> for StartPage {
    fn from(page: roci_api::StartPage) -> Self {
        Self {
            cards: convert_all(page.cards),
            next_change_at: page.next_change_at,
        }
    }
}

impl From<roci_api::StartCard> for StartCard {
    fn from(card: roci_api::StartCard) -> Self {
        use roci_api::StartCard as Card;
        match card {
            Card::Meeting(upcoming) => Self::Meeting {
                upcoming: (*upcoming).into(),
            },
            Card::Approval(run) => Self::Approval { run: (*run).into() },
            Card::Result(run) => Self::Result { run: (*run).into() },
            Card::Todo(todo) => Self::Todo { todo: (*todo).into() },
            Card::FirstRecording => Self::FirstRecording,
            Card::ConnectCalendar => Self::ConnectCalendar,
            Card::MorningPlan(id) => Self::MorningPlan { routine_id: id.0 },
        }
    }
}
