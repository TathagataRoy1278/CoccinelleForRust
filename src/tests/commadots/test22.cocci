@@
identifier f;
type E;
@@

pub async fn f(...) -> Result<reqwest::Response, E> {
...
- let resp = configuration.client.execute(req).await?;
- ...
+ configuration.client.execute(req).await?
}
