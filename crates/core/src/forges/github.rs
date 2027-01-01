use std::collections::HashSet;
use std::time::Duration;

use octocrab::{Octocrab, Page};
use serde::Deserialize;

use super::{ForgeAddress, ForgeClient, ForgeError, PullRequest, Ticket};

const GHOST: &str = "ghost";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_TIMEOUT: Duration = Duration::from_secs(30);
const API: &str = "https://api.github.com";
const OPEN: [(&str, &str); 2] = [("state", "open"), ("per_page", "100")];

pub struct GitHub {
    octocrab: Octocrab,
}

impl GitHub {
    pub fn new(token: String) -> Result<Self, ForgeError> {
        Self::at(API, token, READ_TIMEOUT)
    }

    pub fn at(base_uri: &str, token: String, read_timeout: Duration) -> Result<Self, ForgeError> {
        let octocrab = Octocrab::builder()
            .set_connect_timeout(Some(CONNECT_TIMEOUT))
            .set_read_timeout(Some(read_timeout))
            .base_uri(base_uri)
            .and_then(|builder| builder.personal_token(token).build())
            .map_err(failed)?;
        Ok(Self { octocrab })
    }

    async fn open(&self, project: &ForgeAddress, list: &str) -> Result<Vec<Item>, ForgeError> {
        let route = format!("/repos/{}/{list}", project.path);
        let first: Page<Item> = self
            .octocrab
            .get(route, Some(&OPEN))
            .await
            .map_err(failed)?;
        let mut items = self.octocrab.all_pages(first).await.map_err(failed)?;
        let mut seen = HashSet::new();
        items.retain(|item| seen.insert(item.number));
        Ok(items)
    }
}

impl ForgeClient for GitHub {
    async fn tickets(&self, project: &ForgeAddress) -> Result<Vec<Ticket>, ForgeError> {
        let items = self.open(project, "issues").await?;
        Ok(items
            .into_iter()
            .filter(|item| item.pull_request.is_none())
            .map(Item::into_ticket)
            .collect())
    }

    async fn pull_requests(&self, project: &ForgeAddress) -> Result<Vec<PullRequest>, ForgeError> {
        let items = self.open(project, "pulls").await?;
        Ok(items.into_iter().map(Item::into_pull_request).collect())
    }
}

#[derive(Deserialize)]
struct Item {
    number: u32,
    title: String,
    body: Option<String>,
    user: Option<User>,
    created_at: String,
    html_url: String,
    pull_request: Option<serde::de::IgnoredAny>,
    head: Option<Head>,
}

#[derive(Deserialize)]
struct Head {
    #[serde(rename = "ref")]
    branch: String,
}

#[derive(Deserialize)]
struct User {
    login: String,
}

impl Item {
    fn into_ticket(self) -> Ticket {
        Ticket {
            number: self.number,
            title: self.title,
            body: self.body.unwrap_or_default(),
            author: author(self.user),
            opened_at: self.created_at,
            url: self.html_url,
        }
    }

    fn into_pull_request(self) -> PullRequest {
        PullRequest {
            number: self.number,
            title: self.title,
            author: author(self.user),
            opened_at: self.created_at,
            url: self.html_url,
            branch: self.head.map(|head| head.branch).unwrap_or_default(),
        }
    }
}

fn author(user: Option<User>) -> String {
    user.map_or_else(|| GHOST.to_string(), |user| user.login)
}

fn failed(error: octocrab::Error) -> ForgeError {
    match error {
        octocrab::Error::GitHub { source, .. } => ForgeError::Failed(source.message),
        other => ForgeError::Failed(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::matchers::{header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    const TOKEN: &str = "a-token";

    fn sylius() -> ForgeAddress {
        ForgeAddress::from_remote("https://github.com/Sylius/Sylius").unwrap()
    }

    fn item(number: u64, title: &str) -> serde_json::Value {
        json!({
            "number": number,
            "title": title,
            "user": { "login": "GSadee" },
            "created_at": "2026-12-10T08:00:00Z",
            "html_url": format!("https://github.com/Sylius/Sylius/pull/{number}"),
            "head": { "ref": format!("fix/#{number}-work") },
        })
    }

    async fn github(server: &MockServer) -> GitHub {
        GitHub::at(&server.uri(), TOKEN.to_string(), Duration::from_secs(5)).unwrap()
    }

    #[tokio::test]
    async fn lists_the_open_pull_requests_of_a_project() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/repos/Sylius/Sylius/pulls"))
            .and(query_param("state", "open"))
            .and(header("authorization", format!("Bearer {TOKEN}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!([item(19410, "Upmerge")])))
            .mount(&server)
            .await;

        let pulls = github(&server).await.pull_requests(&sylius()).await;

        assert_eq!(
            pulls,
            Ok(vec![PullRequest {
                number: 19410,
                title: "Upmerge".into(),
                author: "GSadee".into(),
                opened_at: "2026-12-10T08:00:00Z".into(),
                url: "https://github.com/Sylius/Sylius/pull/19410".into(),
                branch: "fix/#19410-work".into(),
            }])
        );
    }

    #[tokio::test]
    async fn lists_the_open_tickets_without_the_pull_requests() {
        let server = MockServer::start().await;
        let mut pull = item(19410, "Upmerge");
        pull["pull_request"] =
            json!({ "url": "https://api.github.com/repos/Sylius/Sylius/pulls/19410" });
        Mock::given(method("GET"))
            .and(path("/repos/Sylius/Sylius/issues"))
            .and(query_param("state", "open"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!([item(19400, "Broken cart"), pull])),
            )
            .mount(&server)
            .await;

        let tickets = github(&server).await.tickets(&sylius()).await;

        assert_eq!(
            tickets.map(|tickets| tickets
                .into_iter()
                .map(|ticket| ticket.number)
                .collect::<Vec<_>>()),
            Ok(vec![19400])
        );
    }

    #[tokio::test]
    async fn a_ticket_carries_its_body() {
        let server = MockServer::start().await;
        let mut written = item(19400, "Broken cart");
        written["body"] = json!("Totals are wrong");
        let mut blank = item(19401, "Slow search");
        blank["body"] = json!(null);
        Mock::given(method("GET"))
            .and(path("/repos/Sylius/Sylius/issues"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!([written, blank])))
            .mount(&server)
            .await;

        let tickets = github(&server).await.tickets(&sylius()).await;

        assert_eq!(
            tickets.map(|tickets| tickets
                .into_iter()
                .map(|ticket| ticket.body)
                .collect::<Vec<_>>()),
            Ok(vec!["Totals are wrong".to_string(), String::new()])
        );
    }

    #[tokio::test]
    async fn reads_every_page_of_a_long_list() {
        let server = MockServer::start().await;
        let next = format!(
            "<{}/repos/Sylius/Sylius/pulls?page=2>; rel=\"next\"",
            server.uri()
        );
        Mock::given(method("GET"))
            .and(path("/repos/Sylius/Sylius/pulls"))
            .and(query_param("page", "2"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!([item(2, "Second")])))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/repos/Sylius/Sylius/pulls"))
            .and(query_param("state", "open"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("link", next.as_str())
                    .set_body_json(json!([item(1, "First")])),
            )
            .mount(&server)
            .await;

        let pulls = github(&server).await.pull_requests(&sylius()).await;

        assert_eq!(
            pulls.map(|pulls| pulls
                .into_iter()
                .map(|pull| pull.number)
                .collect::<Vec<_>>()),
            Ok(vec![1, 2])
        );
    }

    #[tokio::test]
    async fn an_item_shifted_onto_the_next_page_is_listed_once() {
        let server = MockServer::start().await;
        let next = format!(
            "<{}/repos/Sylius/Sylius/pulls?page=2>; rel=\"next\"",
            server.uri()
        );
        Mock::given(method("GET"))
            .and(path("/repos/Sylius/Sylius/pulls"))
            .and(query_param("page", "2"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!([item(2, "Second"), item(3, "Third")])),
            )
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/repos/Sylius/Sylius/pulls"))
            .and(query_param("state", "open"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("link", next.as_str())
                    .set_body_json(json!([item(1, "First"), item(2, "Second")])),
            )
            .mount(&server)
            .await;

        let pulls = github(&server).await.pull_requests(&sylius()).await;

        assert_eq!(
            pulls.map(|pulls| pulls
                .into_iter()
                .map(|pull| pull.number)
                .collect::<Vec<_>>()),
            Ok(vec![1, 2, 3])
        );
    }

    #[tokio::test]
    async fn a_refused_request_gives_github_s_reason() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(
                ResponseTemplate::new(401).set_body_json(json!({ "message": "Bad credentials" })),
            )
            .mount(&server)
            .await;

        let pulls = github(&server).await.pull_requests(&sylius()).await;

        assert_eq!(pulls, Err(ForgeError::Failed("Bad credentials".into())));
    }

    #[tokio::test]
    async fn talks_to_github_s_api_by_default() {
        assert!(GitHub::new(TOKEN.to_string()).is_ok());
    }

    #[tokio::test]
    async fn an_unreadable_answer_is_an_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_string("not json"))
            .mount(&server)
            .await;

        let pulls = github(&server).await.pull_requests(&sylius()).await;

        assert!(matches!(pulls, Err(ForgeError::Failed(_))), "{pulls:?}");
    }

    #[tokio::test]
    async fn an_item_without_an_author_is_kept() {
        let server = MockServer::start().await;
        let mut orphan = item(19300, "Opened by a deleted account");
        orphan["user"] = serde_json::Value::Null;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!([orphan])))
            .mount(&server)
            .await;

        let pulls = github(&server).await.pull_requests(&sylius()).await;

        assert_eq!(
            pulls.map(|pulls| pulls
                .into_iter()
                .map(|pull| pull.author)
                .collect::<Vec<_>>()),
            Ok(vec!["ghost".to_string()])
        );
    }

    #[tokio::test]
    async fn a_forge_that_does_not_answer_in_time_is_an_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!([]))
                    .set_delay(Duration::from_secs(5)),
            )
            .mount(&server)
            .await;
        let github =
            GitHub::at(&server.uri(), TOKEN.to_string(), Duration::from_millis(200)).unwrap();

        let pulls = github.pull_requests(&sylius()).await;

        assert!(matches!(pulls, Err(ForgeError::Failed(_))), "{pulls:?}");
    }
}
