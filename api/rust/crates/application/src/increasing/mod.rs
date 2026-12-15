//! Event subscriber that counts distinct created courses. Idempotent, because delivery is at-least-once.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use domain::COURSE_CREATED;
use kit::{BoxError, Context, DomainEvent, EventHandler};

#[derive(Debug, Default)]
pub struct CounterService {
    seen: Mutex<HashSet<String>>,
}

impl CounterService {
    pub fn increase(&self, course_id: &str) {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(course_id.to_owned());
    }

    #[must_use]
    pub fn total(&self) -> usize {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner).len()
    }
}

pub struct IncreaseOnCourseCreated {
    counter: Arc<CounterService>,
}

impl IncreaseOnCourseCreated {
    #[must_use]
    pub fn new(counter: Arc<CounterService>) -> Self {
        Self { counter }
    }
}

#[async_trait]
impl EventHandler for IncreaseOnCourseCreated {
    async fn handle(&self, _ctx: &Context, event: &DomainEvent) -> Result<(), BoxError> {
        if event.type_name != COURSE_CREATED {
            return Err(format!("unexpected event {}", event.type_name).into());
        }
        // The aggregate id of a course event is the course id.
        self.counter.increase(&event.aggregate_id);
        Ok(())
    }
}
