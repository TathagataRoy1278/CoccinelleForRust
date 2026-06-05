pub async fn fonts_get(configuration: &configuration::Configuration, limit: Option<i32>, search: Option<&str>, sort: Option<Vec<String>>, sort_type: Option<models::SortType>, cursor_id: Option<&str>, cursor_values: Option<Vec<String>>, cursor_duplicates: Option<bool>, cursor_data_types: Option<Vec<String>>) -> Result<reqwest::Response, Error<FontsGetError>> {
    // add a prefix to parameters to efficiently prevent name collisions
    let p_query_limit = limit;
    let p_query_search = search;
    let p_query_sort = sort;
    let p_query_sort_type = sort_type;
    let p_query_cursor_id = cursor_id;
    let p_query_cursor_values = cursor_values;
    let p_query_cursor_duplicates = cursor_duplicates;
    let p_query_cursor_data_types = cursor_data_types;

    let uri_str = format!("{}/fonts", configuration.base_path);
    let mut req_builder = configuration.client.request(reqwest::Method::GET, &uri_str);

    if let Some(ref param_value) = p_query_limit {
        req_builder = req_builder.query(&[("limit", &param_value.to_string())]);
    }
    if let Some(ref param_value) = p_query_search {
        req_builder = req_builder.query(&[("search", &param_value.to_string())]);
    }
    if let Some(ref param_value) = p_query_sort {
        req_builder = match "multi" {
            "multi" => req_builder.query(&param_value.into_iter().map(|p| ("sort".to_owned(), p.to_string())).collect::<Vec<(std::string::String, std::string::String)>>()),
            _ => req_builder.query(&[("sort", &param_value.into_iter().map(|p| p.to_string()).collect::<Vec<String>>().join(",").to_string())]),
        };
    }
    if let Some(ref param_value) = p_query_sort_type {
        req_builder = req_builder.query(&[("sortType", &param_value.to_string())]);
    }
    if let Some(ref param_value) = p_query_cursor_id {
        req_builder = req_builder.query(&[("cursorId", &param_value.to_string())]);
    }
    if let Some(ref param_value) = p_query_cursor_values {
        req_builder = match "pipes" {
            "multi" => req_builder.query(&param_value.into_iter().map(|p| ("cursorValues".to_owned(), p.to_string())).collect::<Vec<(std::string::String, std::string::String)>>()),
            _ => req_builder.query(&[("cursorValues", &param_value.into_iter().map(|p| p.to_string()).collect::<Vec<String>>().join(",").to_string())]),
        };
    }
    if let Some(ref param_value) = p_query_cursor_duplicates {
        req_builder = req_builder.query(&[("cursorDuplicates", &param_value.to_string())]);
    }
    if let Some(ref param_value) = p_query_cursor_data_types {
        req_builder = match "pipes" {
            "multi" => req_builder.query(&param_value.into_iter().map(|p| ("cursorDataTypes".to_owned(), p.to_string())).collect::<Vec<(std::string::String, std::string::String)>>()),
            _ => req_builder.query(&[("cursorDataTypes", &param_value.into_iter().map(|p| p.to_string()).collect::<Vec<String>>().join(",").to_string())]),
        };
    }
    if let Some(ref user_agent) = configuration.user_agent {
        req_builder = req_builder.header(reqwest::header::USER_AGENT, user_agent.clone());
    }
    if let Some(ref apikey) = configuration.api_key {
        let key = apikey.key.clone();
        let value = match apikey.prefix {
            Some(ref prefix) => format!("{} {}", prefix, key),
            None => key,
        };
        req_builder = req_builder.header("authorization", value);
    };

    let req = req_builder.build()?;
    let resp = configuration.client.execute(req).await?;

    let status = resp.status();
    let content_type = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream");
    let content_type = super::ContentType::from(content_type);

    if !status.is_client_error() && !status.is_server_error() {
        let content = resp.text().await?;
        match content_type {
            ContentType::Json => serde_json::from_str(&content).map_err(Error::from),
            ContentType::Text => return Err(Error::from(serde_json::Error::custom("Received `text/plain` content type response that cannot be converted to `models::FontsGet200Response`"))),
            ContentType::Unsupported(unknown_type) => return Err(Error::from(serde_json::Error::custom(format!("Received `{unknown_type}` content type response that cannot be converted to `models::FontsGet200Response`")))),
        }
    } else {
        let content = resp.text().await?;
        let entity: Option<FontsGetError> = serde_json::from_str(&content).ok();
        Err(Error::ResponseError(ResponseContent { status, content, entity }))
    }
}
