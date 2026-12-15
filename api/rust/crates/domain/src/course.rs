use kit::DomainEvent;

use crate::errors::DomainError;
use crate::events::{COURSE_CREATED, EventMeta, json_string};
use crate::values::{AuthorId, CourseDuration, CourseId, CourseName};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Course {
    id: CourseId,
    name: CourseName,
    duration: CourseDuration,
    author_id: AuthorId,
    events: Vec<DomainEvent>,
}

impl Course {
    /// Validates the primitives and records one `course.created` event.
    ///
    /// # Errors
    /// The first invalid value, checked in order: id, name, duration, author.
    pub fn create(id: &str, name: &str, duration: &str, author_id: &str, meta: EventMeta) -> Result<Self, DomainError> {
        let id = CourseId::parse(id)?;
        let name = CourseName::parse(name)?;
        let duration = CourseDuration::parse(duration)?;
        let author_id = AuthorId::parse(author_id)?;
        let payload = format!(
            "{{\"courseId\":{},\"name\":{},\"authorId\":{}}}",
            json_string(id.as_str()),
            json_string(name.as_str()),
            json_string(author_id.as_str()),
        );
        let event = DomainEvent {
            type_name: COURSE_CREATED,
            id: meta.event_id,
            occurred_on: meta.occurred_on,
            aggregate_id: id.as_str().to_owned(),
            payload,
        };
        Ok(Self {
            id,
            name,
            duration,
            author_id,
            events: vec![event],
        })
    }

    #[must_use]
    pub fn id(&self) -> &CourseId {
        &self.id
    }

    #[must_use]
    pub fn name(&self) -> &CourseName {
        &self.name
    }

    #[must_use]
    pub fn duration(&self) -> &CourseDuration {
        &self.duration
    }

    #[must_use]
    pub fn author_id(&self) -> &AuthorId {
        &self.author_id
    }

    /// Returns the recorded events and forgets them.
    pub fn pull_events(&mut self) -> Vec<DomainEvent> {
        std::mem::take(&mut self.events)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;

    const ID: &str = "33333333-3333-4333-8333-333333333333";
    const AUTHOR: &str = "11111111-1111-4111-8111-111111111111";

    fn meta() -> EventMeta {
        EventMeta {
            event_id: "e-1".to_owned(),
            occurred_on: UNIX_EPOCH + Duration::from_secs(1_767_225_600),
        }
    }

    #[test]
    fn create_records_exactly_one_course_created_event() {
        let mut course = Course::create(ID, "  Hexagonal  ", "4h", AUTHOR, meta()).expect("valid course");

        assert_eq!(course.name().as_str(), "Hexagonal");
        let events = course.pull_events();
        assert_eq!(events.len(), 1);
        let event = &events[0];
        assert_eq!(event.type_name, "course.created");
        assert_eq!(event.id, "e-1");
        assert_eq!(event.aggregate_id, ID);
        assert_eq!(event.occurred_on, meta().occurred_on);
        assert_eq!(
            event.payload,
            format!("{{\"courseId\":\"{ID}\",\"name\":\"Hexagonal\",\"authorId\":\"{AUTHOR}\"}}")
        );
    }

    #[test]
    fn pull_events_forgets_the_events() {
        let mut course = Course::create(ID, "Name", "4h", AUTHOR, meta()).expect("valid course");
        course.pull_events();
        assert!(course.pull_events().is_empty());
    }

    #[test]
    fn create_normalises_the_ids_so_the_event_carries_lowercase_ids() {
        let course = Course::create(&ID.to_uppercase(), "Name", "4h", &AUTHOR.to_uppercase(), meta()).expect("valid");
        assert_eq!(course.id().as_str(), ID);
        assert_eq!(course.author_id().as_str(), AUTHOR);
    }

    #[test]
    fn create_rejects_each_invalid_value_with_its_own_error() {
        assert_eq!(
            Course::create("x", "Name", "4h", AUTHOR, meta()),
            Err(DomainError::InvalidCourseId)
        );
        assert_eq!(
            Course::create(ID, "   ", "4h", AUTHOR, meta()),
            Err(DomainError::EmptyCourseName)
        );
        assert_eq!(
            Course::create(ID, "Name", "", AUTHOR, meta()),
            Err(DomainError::EmptyCourseDuration)
        );
        assert_eq!(
            Course::create(ID, "Name", "4h", "nope", meta()),
            Err(DomainError::InvalidAuthorId)
        );
    }

    #[test]
    fn create_reports_the_first_invalid_value_in_order() {
        assert_eq!(
            Course::create("x", "   ", "", "nope", meta()),
            Err(DomainError::InvalidCourseId)
        );
    }
}
