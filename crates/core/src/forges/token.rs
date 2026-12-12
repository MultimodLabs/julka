use super::ForgeError;

pub trait TokenSource {
    fn token(&self) -> impl Future<Output = Result<String, ForgeError>> + Send;
}
