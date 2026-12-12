use crate::projects::StorageError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketBranch {
    pub ticket: u32,
    pub branch: String,
    pub title: Option<String>,
}

pub trait TicketLinks {
    fn link_ticket(
        &self,
        project: &str,
        ticket: u32,
        branch: &str,
        title: &str,
    ) -> Result<(), StorageError>;
    fn ticket_branches(&self, project: &str) -> Result<Vec<TicketBranch>, StorageError>;
}
