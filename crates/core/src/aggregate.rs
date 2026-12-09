use crate::error::{DomainError, DomainResult};

pub trait AggregateRoot {
    type Id: Clone + Eq + core::hash::Hash + core::fmt::Debug;
    fn id(&self) -> &Self::Id;
    fn version(&self) -> u64;
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ExpectedVersion {
    Any,
    Exact(u64),
}

impl ExpectedVersion {
    pub fn matches(self, actual: u64) -> bool {
        match self {
            ExpectedVersion::Any => true,
            ExpectedVersion::Exact(v) => v == actual,
        }
    }

    pub fn check(self, actual: u64) -> DomainResult<()> {
        if self.matches(actual) {
            Ok(())
        } else {
            Err(DomainError::conflict(format!(
                "optimistic concurrency check failed (expected: {self:?}, actual: {actual})"
            )))
        }
    }
}

pub trait Aggregate: AggregateRoot {
    type Command: Clone + core::fmt::Debug;
    type Event: Clone + core::fmt::Debug;
    type Error: core::fmt::Debug;
    fn apply(&mut self, event: &Self::Event);
    fn handle(&self, command: &Self::Command) -> Result<Vec<Self::Event>, Self::Error>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AggregateId;

    // Test aggregate for verifying aggregate semantics
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct TestAggregate {
        id: AggregateId,
        value: i32,
        version: u64,
    }

    impl AggregateRoot for TestAggregate {
        type Id = AggregateId;

        fn id(&self) -> &Self::Id {
            &self.id
        }

        fn version(&self) -> u64 {
            self.version
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum TestCommand {
        Increment(i32),
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum TestEvent {
        ValueChanged(i32),
    }

    impl Aggregate for TestAggregate {
        type Command = TestCommand;
        type Event = TestEvent;
        type Error = DomainError;

        fn apply(&mut self, event: &Self::Event) {
            match event {
                TestEvent::ValueChanged(delta) => {
                    self.value += delta;
                }
            }
            self.version += 1;
        }

        fn handle(&self, command: &Self::Command) -> Result<Vec<Self::Event>, Self::Error> {
            match command {
                TestCommand::Increment(amount) => {
                    if *amount <= 0 {
                        return Err(DomainError::validation("amount must be positive"));
                    }
                    Ok(vec![TestEvent::ValueChanged(*amount)])
                }
            }
        }
    }

    impl TestAggregate {
        fn new(id: AggregateId) -> Self {
            Self {
                id,
                value: 0,
                version: 0,
            }
        }

        fn value(&self) -> i32 {
            self.value
        }
    }

    #[test]
    fn handle_does_not_mutate_state() {
        let agg = TestAggregate::new(AggregateId::new());
        let initial_value = agg.value();
        let initial_version = agg.version();

        // Call handle multiple times
        let cmd = TestCommand::Increment(5);
        let events1 = agg.handle(&cmd).unwrap();
        let value_after_handle1 = agg.value();
        let version_after_handle1 = agg.version();

        let events2 = agg.handle(&cmd).unwrap();
        let value_after_handle2 = agg.value();
        let version_after_handle2 = agg.version();

        // State should remain unchanged
        assert_eq!(value_after_handle1, initial_value);
        assert_eq!(value_after_handle2, initial_value);
        assert_eq!(version_after_handle1, initial_version);
        assert_eq!(version_after_handle2, initial_version);

        // Events should be identical
        assert_eq!(events1, events2);
    }

    #[test]
    fn apply_is_deterministic() {
        let id = AggregateId::new();
        let event1 = TestEvent::ValueChanged(10);
        let event2 = TestEvent::ValueChanged(5);
        let event3 = TestEvent::ValueChanged(-3);

        // Apply same events to two separate aggregates
        let mut agg1 = TestAggregate::new(id);
        agg1.apply(&event1);
        agg1.apply(&event2);
        agg1.apply(&event3);

        let mut agg2 = TestAggregate::new(id);
        agg2.apply(&event1);
        agg2.apply(&event2);
        agg2.apply(&event3);

        // Both should be in identical state
        assert_eq!(agg1.value(), agg2.value());
        assert_eq!(agg1.version(), agg2.version());
        assert_eq!(agg1.value(), 12); // 10 + 5 - 3
        assert_eq!(agg1.version(), 3);
    }

    #[test]
    fn apply_updates_state() {
        let mut agg = TestAggregate::new(AggregateId::new());
        assert_eq!(agg.value(), 0);
        assert_eq!(agg.version(), 0);

        let event = TestEvent::ValueChanged(7);
        agg.apply(&event);

        assert_eq!(agg.value(), 7);
        assert_eq!(agg.version(), 1);
    }

    #[test]
    fn expected_version_any_always_matches() {
        assert!(ExpectedVersion::Any.matches(0));
        assert!(ExpectedVersion::Any.matches(42));
        assert!(ExpectedVersion::Any.matches(u64::MAX));
    }

    #[test]
    fn expected_version_exact_matches_correctly() {
        assert!(ExpectedVersion::Exact(5).matches(5));
        assert!(!ExpectedVersion::Exact(5).matches(4));
        assert!(!ExpectedVersion::Exact(5).matches(6));
    }

    #[test]
    fn expected_version_check_succeeds_on_match() {
        assert!(ExpectedVersion::Exact(10).check(10).is_ok());
        assert!(ExpectedVersion::Any.check(999).is_ok());
    }

    #[test]
    fn expected_version_check_fails_on_mismatch() {
        let err = ExpectedVersion::Exact(10).check(11).unwrap_err();
        match err {
            DomainError::Conflict(_) => {}
            _ => panic!("Expected Conflict error for version mismatch"),
        }
    }
}
