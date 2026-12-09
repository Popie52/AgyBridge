#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationState {
    Received,
    Validated,
    Authorized,
    AwaitingApproval,
    Accepted,
    Queued,
    Preparing,
    Running,
    Verifying,
    CancellationRequested,
    ReconciliationRequired,
    Succeeded,
    Failed,
    Cancelled,
    TimedOut,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTransition {
    pub from: OperationState,
    pub to: OperationState,
}

impl OperationState {
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Succeeded | Self::Failed | Self::Cancelled | Self::TimedOut | Self::Interrupted
        )
    }

    pub const fn transition(self, next: Self) -> Result<Self, InvalidTransition> {
        use OperationState::*;
        let allowed = matches!(
            (self, next),
            (Received, Validated | Failed)
                | (Validated, Authorized | Failed)
                | (Authorized, AwaitingApproval | Accepted | Failed)
                | (AwaitingApproval, Accepted | Cancelled | Failed)
                | (Accepted, Queued | Cancelled | Failed)
                | (Queued, Preparing | Cancelled | Failed)
                | (
                    Preparing,
                    Running | CancellationRequested | Failed | Interrupted | ReconciliationRequired
                )
                | (
                    Running,
                    Verifying
                        | CancellationRequested
                        | Failed
                        | TimedOut
                        | Interrupted
                        | ReconciliationRequired
                )
                | (
                    Verifying,
                    Succeeded
                        | Failed
                        | CancellationRequested
                        | ReconciliationRequired
                        | Interrupted
                )
                | (
                    CancellationRequested,
                    Cancelled | Verifying | ReconciliationRequired
                )
                | (
                    ReconciliationRequired,
                    Verifying | Failed | Interrupted | Cancelled | TimedOut
                )
        );
        if allowed {
            Ok(next)
        } else {
            Err(InvalidTransition {
                from: self,
                to: next,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OperationState::*;
    use super::*;

    #[test]
    fn normal_execution_lifecycle() {
        let path = [
            Received, Validated, Authorized, Accepted, Queued, Preparing, Running, Verifying,
            Succeeded,
        ];
        for pair in path.windows(2) {
            assert_eq!(pair[0].transition(pair[1]), Ok(pair[1]));
        }
    }

    #[test]
    fn approval_path() {
        assert_eq!(
            Authorized.transition(AwaitingApproval),
            Ok(AwaitingApproval)
        );
        assert_eq!(AwaitingApproval.transition(Accepted), Ok(Accepted));
        assert!(AwaitingApproval.transition(Running).is_err());
    }

    #[test]
    fn cannot_skip_validation_or_verification() {
        assert!(Received.transition(Running).is_err());
        assert!(Received.transition(Succeeded).is_err());
        assert!(Running.transition(Succeeded).is_err());
    }

    #[test]
    fn terminal_states_cannot_be_reopened() {
        let states = [
            Received,
            Validated,
            Authorized,
            AwaitingApproval,
            Accepted,
            Queued,
            Preparing,
            Running,
            Verifying,
            CancellationRequested,
            ReconciliationRequired,
            Succeeded,
            Failed,
            Cancelled,
            TimedOut,
            Interrupted,
        ];
        for from in states.into_iter().filter(|s| s.is_terminal()) {
            for to in states {
                assert_eq!(from.transition(to), Err(InvalidTransition { from, to }));
            }
        }
    }

    #[test]
    fn cancellation_requires_intermediate_state() {
        assert!(Running.transition(Cancelled).is_err());
        assert_eq!(
            Running.transition(CancellationRequested),
            Ok(CancellationRequested)
        );
        assert_eq!(CancellationRequested.transition(Cancelled), Ok(Cancelled));
    }

    #[test]
    fn uncertain_outcome_cannot_blindly_restart() {
        assert_eq!(
            Running.transition(ReconciliationRequired),
            Ok(ReconciliationRequired)
        );
        assert!(ReconciliationRequired.transition(Running).is_err());
        assert!(ReconciliationRequired.transition(Queued).is_err());
    }
}
