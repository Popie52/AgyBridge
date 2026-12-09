#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryState {
    Pending,
    InFlight,
    Acknowledged,
    Uncertain,
    Failed,
    ReconciliationRequired,
    Revoked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidDeliveryTransition {
    pub from: DeliveryState,
    pub to: DeliveryState,
}

impl DeliveryState {
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Acknowledged | Self::Failed | Self::Revoked)
    }

    pub const fn transition(self, next: Self) -> Result<Self, InvalidDeliveryTransition> {
        use DeliveryState::*;
        if matches!(
            (self, next),
            (Pending, InFlight | Failed | Revoked)
                | (InFlight, Acknowledged | Uncertain | Failed | Revoked)
                | (Uncertain, ReconciliationRequired | Revoked)
                | (
                    ReconciliationRequired,
                    Acknowledged | Failed | Pending | Revoked
                )
        ) {
            Ok(next)
        } else {
            Err(InvalidDeliveryTransition {
                from: self,
                to: next,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DeliveryState::*;

    #[test]
    fn normal_delivery_lifecycle() {
        assert_eq!(Pending.transition(InFlight), Ok(InFlight));
        assert_eq!(InFlight.transition(Acknowledged), Ok(Acknowledged));
    }

    #[test]
    fn cannot_acknowledge_before_attempt() {
        assert!(Pending.transition(Acknowledged).is_err());
    }

    #[test]
    fn uncertain_delivery_requires_reconciliation() {
        assert_eq!(InFlight.transition(Uncertain), Ok(Uncertain));
        assert!(Uncertain.transition(Pending).is_err());
        assert!(Uncertain.transition(InFlight).is_err());
        assert_eq!(
            Uncertain.transition(ReconciliationRequired),
            Ok(ReconciliationRequired)
        );
    }

    #[test]
    fn reconciled_delivery_can_be_classified() {
        assert_eq!(
            ReconciliationRequired.transition(Acknowledged),
            Ok(Acknowledged)
        );
        assert_eq!(ReconciliationRequired.transition(Failed), Ok(Failed));
        assert_eq!(ReconciliationRequired.transition(Pending), Ok(Pending));
    }

    #[test]
    fn terminal_deliveries_cannot_reopen() {
        let states = [
            Pending,
            InFlight,
            Acknowledged,
            Uncertain,
            Failed,
            ReconciliationRequired,
            Revoked,
        ];
        for from in states.into_iter().filter(|s| s.is_terminal()) {
            for to in states {
                assert!(from.transition(to).is_err());
            }
        }
    }

    #[test]
    fn revoked_delivery_cannot_be_retried() {
        assert_eq!(Pending.transition(Revoked), Ok(Revoked));
        assert_eq!(InFlight.transition(Revoked), Ok(Revoked));
        assert!(Revoked.transition(InFlight).is_err());
    }
}
