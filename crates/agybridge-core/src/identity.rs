use std::fmt;

macro_rules! identity_type {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name([u8; 16]);
        impl $name {
            pub fn from_bytes(bytes: [u8; 16]) -> Option<Self> {
                (bytes != [0; 16]).then_some(Self(bytes))
            }
            pub const fn as_bytes(&self) -> &[u8; 16] {
                &self.0
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                for byte in self.0 {
                    write!(f, "{byte:02x}")?;
                }
                Ok(())
            }
        }
    };
}

identity_type!(InstallationId);
identity_type!(PrincipalId);
identity_type!(ProjectId);
identity_type!(SessionId);
identity_type!(WorkspaceId);
identity_type!(ConversationBindingId);
identity_type!(OperationId);
identity_type!(TaskId);
identity_type!(AgentId);
identity_type!(DeliveryId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Revision(u64);
impl Revision {
    pub const INITIAL: Self = Self(0);
    pub const fn value(self) -> u64 {
        self.0
    }
    pub fn next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceBinding {
    workspace: WorkspaceId,
    revision: Revision,
}
impl WorkspaceBinding {
    pub const fn new(workspace: WorkspaceId, revision: Revision) -> Self {
        Self {
            workspace,
            revision,
        }
    }
    pub const fn workspace(self) -> WorkspaceId {
        self.workspace
    }
    pub const fn revision(self) -> Revision {
        self.revision
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationScope {
    session: SessionId,
    conversation: ConversationBindingId,
    binding_revision: Revision,
    workspace: Option<WorkspaceBinding>,
}
impl OperationScope {
    pub const fn new(
        session: SessionId,
        conversation: ConversationBindingId,
        binding_revision: Revision,
        workspace: Option<WorkspaceBinding>,
    ) -> Self {
        Self {
            session,
            conversation,
            binding_revision,
            workspace,
        }
    }
    pub const fn session(self) -> SessionId {
        self.session
    }
    pub const fn conversation(self) -> ConversationBindingId {
        self.conversation
    }
    pub const fn binding_revision(self) -> Revision {
        self.binding_revision
    }
    pub const fn workspace(self) -> Option<WorkspaceBinding> {
        self.workspace
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zero_identifiers_are_rejected() {
        assert!(SessionId::from_bytes([0; 16]).is_none());
    }
    #[test]
    fn identifiers_preserve_bytes() {
        let id = SessionId::from_bytes([1; 16]).unwrap();
        assert_eq!(id.as_bytes(), &[1; 16]);
        assert_eq!(id.to_string(), "01010101010101010101010101010101");
    }
    #[test]
    fn revision_advances_without_wrapping() {
        assert_eq!(Revision::INITIAL.next().unwrap().value(), 1);
        assert!(Revision(u64::MAX).next().is_none());
    }
    #[test]
    fn accepted_scope_retains_original_workspace() {
        let a = WorkspaceBinding::new(WorkspaceId::from_bytes([1; 16]).unwrap(), Revision::INITIAL);
        let scope = OperationScope::new(
            SessionId::from_bytes([2; 16]).unwrap(),
            ConversationBindingId::from_bytes([3; 16]).unwrap(),
            Revision::INITIAL,
            Some(a),
        );
        let b = WorkspaceBinding::new(
            WorkspaceId::from_bytes([4; 16]).unwrap(),
            Revision::INITIAL.next().unwrap(),
        );
        assert_eq!(scope.workspace(), Some(a));
        assert_ne!(scope.workspace(), Some(b));
    }
}
