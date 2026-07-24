use uuid::Uuid;

/// The one seam between "generate a new random id" and application code.
/// `infrastructure::identifier::UuidGenerator` is the real
/// implementation; tests can inject a sequence of fixed ids.
pub trait IdentifierGenerator: Send + Sync {
    fn new_id(&self) -> Uuid;
}
