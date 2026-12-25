//! Knowledge: the people, organizations and projects the user works with, how they relate, and the names meetings heard.

use roci_core::integrations::calendar::CalendarEvent;
use roci_core::knowledge::{
    self, EntityCard, EntityDetail, EntityEdit, EntityHit, EntityId, EntityRef, GraphView, HeardName, MeetingRelations,
    PersonBrief, SavedEntity, SelfQuestion, write_entities,
};
use roci_core::meetings::calendar_meta::make_calendar_meta;
use roci_core::meetings::{MeetingId, TodoId};
use roci_core::now_ms;

use crate::{ApiResult, Backend};

impl Backend {
    /// Entities (of `kind`, when given) one of whose names matches `query`.
    pub async fn find_entities(&self, query: String, kind: Option<String>, limit: i64) -> ApiResult<Vec<EntityHit>> {
        Ok(self
            .store()
            .read_blocking(move |conn| knowledge::find_entities(conn, &query, kind.as_deref(), limit))
            .await?)
    }

    /// `find_entities`, each as its card.
    pub async fn list_entity_cards(
        &self,
        query: String,
        kind: Option<String>,
        limit: i64,
    ) -> ApiResult<Vec<EntityCard>> {
        Ok(self
            .store()
            .read_blocking(move |conn| knowledge::list_entity_cards(conn, &query, kind.as_deref(), limit))
            .await?)
    }

    /// Everything known about one entity; None when it is gone.
    pub async fn get_entity(&self, id: String) -> ApiResult<Option<EntityDetail>> {
        let id = EntityId(id);
        Ok(self
            .store()
            .read_blocking(move |conn| knowledge::get_entity(conn, &id))
            .await?)
    }

    /// The known people `event` is with, and what is open between them and the user.
    pub async fn prepare_meeting(&self, event: CalendarEvent) -> ApiResult<Vec<PersonBrief>> {
        let event = make_calendar_meta(&event);
        Ok(self
            .store()
            .read_blocking(move |conn| knowledge::prepare_meeting(conn, &event))
            .await?)
    }

    /// Who and what a meeting is linked to, the other names it heard, and the meetings that relate to it.
    pub async fn get_meeting_relations(&self, meeting_id: String) -> ApiResult<MeetingRelations> {
        let id = MeetingId(meeting_id);
        Ok(self
            .store()
            .read_blocking(move |conn| knowledge::get_meeting_relations(conn, &id))
            .await?)
    }

    /// Makes `other` the same entity as `keep`; it can't be undone.
    pub async fn merge_entities(&self, keep: String, other: String) -> ApiResult<()> {
        let (keep, other) = (EntityId(keep), EntityId(other));
        Ok(write_entities(self.store(), move |conn| {
            knowledge::merge_entities(conn, &keep, &other, now_ms())
        })
        .await?)
    }

    /// Takes an entity out of People with the memories about it; meetings keep its name.
    pub async fn remove_entity(&self, id: String) -> ApiResult<()> {
        let id = EntityId(id);
        Ok(write_entities(self.store(), move |conn| knowledge::remove_entity(conn, &id)).await?)
    }

    /// The names meetings heard that are in no one's card, matching `query`.
    pub async fn list_heard_names(&self, query: String, limit: u32) -> ApiResult<Vec<HeardName>> {
        Ok(self
            .store()
            .read_blocking(move |conn| knowledge::list_heard_names(conn, &query, limit as usize))
            .await?)
    }

    /// Says who a name in one meeting is: `entity`, or a new card by that name; that card's id.
    pub async fn link_name(&self, meeting_id: String, heard: EntityRef, entity: Option<String>) -> ApiResult<String> {
        let (meeting, entity) = (MeetingId(meeting_id), entity.map(EntityId));
        let id = write_entities(self.store(), move |conn| {
            knowledge::link_name(conn, &meeting, &heard, entity.as_ref(), now_ms())
        });
        Ok(id.await?.0)
    }

    /// Says the names a meeting links to `entity` are no one of the user's there.
    pub async fn unlink_entity(&self, meeting_id: String, entity: String) -> ApiResult<()> {
        let (meeting, entity) = (MeetingId(meeting_id), EntityId(entity));
        Ok(write_entities(self.store(), move |conn| {
            knowledge::unlink_entity(conn, &meeting, &entity)
        })
        .await?)
    }

    /// Links a meeting to a calendar event, whose guests are then its people; None unlinks it.
    pub async fn attach_event(&self, meeting_id: String, event: Option<CalendarEvent>) -> ApiResult<()> {
        Ok(roci_core::meetings::attach_event(self.store(), MeetingId(meeting_id), event).await?)
    }

    /// Saves a card, or says who else goes by one of its names.
    pub async fn save_entity(&self, edit: EntityEdit) -> ApiResult<SavedEntity> {
        Ok(write_entities(self.store(), move |conn| knowledge::save_entity(conn, edit, now_ms())).await?)
    }

    /// The person the user said they are; None until they say.
    pub async fn get_self(&self) -> ApiResult<Option<EntityHit>> {
        Ok(self.store().read_blocking(knowledge::get_self).await?)
    }

    /// Who the user might be, to ask them; None once they said. `account_name`: this Mac's user.
    pub async fn get_self_question(&self, account_name: String) -> ApiResult<Option<SelfQuestion>> {
        Ok(self
            .store()
            .read_blocking(move |conn| knowledge::get_self_question(conn, &account_name))
            .await?)
    }

    /// Whose an open to-do is; None when no one known goes by its owner's name.
    pub async fn get_todo_owner(&self, id: String) -> ApiResult<Option<EntityHit>> {
        let id = TodoId(id);
        Ok(self
            .store()
            .read_blocking(move |conn| knowledge::get_todo_owner(conn, &id))
            .await?)
    }

    /// Says which person the user is.
    pub async fn set_self(&self, person: String) -> ApiResult<()> {
        let person = EntityId(person);
        Ok(write_entities(self.store(), move |conn| knowledge::set_self(conn, &person)).await?)
    }

    /// The graph around `focus` (an entity id), or the whole graph's top `limit` nodes.
    pub async fn get_knowledge_graph(&self, focus: Option<String>, limit: i64) -> ApiResult<GraphView> {
        Ok(self
            .store()
            .read_blocking(move |conn| knowledge::get_knowledge_graph(conn, focus.as_deref(), limit))
            .await?)
    }
}
