use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use bytes::Bytes;
use common::{QueryResult, Result, Timestamp};
use coordinator::QueryCoordinator;
use serde::Deserialize;
use serde_json;

use crate::query::{QueryRangeRequest, QueryResponse, QueryResultData, ResultItem};

#[derive(Clone)]
pub struct AppState {
    pub coordinator: Arc<QueryCoordinator>,
}

pub async fn query_range(
    Query(params): Query<QueryRangeParams>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let request = match parse_query_range_params(params) {
        Ok(req) => req,
        Err(e) => return Json(QueryResponse::parse_error(e.to_string())),
    };

    if let Err(e) = request.validate() {
        return Json(QueryResponse::parse_error(e.to_string()));
    }

    let time_range = request.to_time_range();
    let result = state
        .coordinator
        .execute_query(&request.query, time_range)
        .await;

    match result {
        Ok(query_result) => {
            let data = QueryResultData::from(query_result);
            Json(QueryResponse::success(data))
        }
        Err(e) => Json(QueryResponse::execution_error(e.to_string())),
    }
}

pub async fn query_range_chunked(
    Query(params): Query<QueryRangeParams>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let request = match parse_query_range_params(params) {
        Ok(req) => req,
        Err(e) => {
            let response = QueryResponse::parse_error(e.to_string());
            let json = serde_json::to_vec(&response).unwrap();
            return json_response(json);
        }
    };

    if let Err(e) = request.validate() {
        let response = QueryResponse::parse_error(e.to_string());
        let json = serde_json::to_vec(&response).unwrap();
        return json_response(json);
    }

    let time_range = request.to_time_range();
    let chunk_size = Some(3600 * 1_000_000_000i64);

    let stream_result = state
        .coordinator
        .execute_query_streaming(&request.query, time_range, chunk_size)
        .await;

    match stream_result {
        Ok(result_stream) => {
            use futures::StreamExt;

            enum ChunkState {
                StreamingItems {
                    stream: coordinator::QueryResultStream<'static>,
                    buffer: std::collections::VecDeque<ResultItem>,
                    first_chunk: bool,
                },
                Done,
            }

            let initial_state = ChunkState::StreamingItems {
                stream: unsafe {
                    std::mem::transmute::<
                        coordinator::QueryResultStream<'_>,
                        coordinator::QueryResultStream<'static>,
                    >(result_stream)
                },
                buffer: std::collections::VecDeque::new(),
                first_chunk: true,
            };

            let stream = futures::stream::unfold(initial_state, |state| async move {
                match state {
                    ChunkState::StreamingItems {
                        mut stream,
                        mut buffer,
                        mut first_chunk,
                    } => {
                        if first_chunk {
                            first_chunk = false;
                            return Some((
                                Ok(Bytes::from_static(
                                    b"{\"status\":\"success\",\"data\":{\"resultType\":\"matrix\",\"result\":[",
                                )),
                                ChunkState::StreamingItems {
                                    stream,
                                    buffer,
                                    first_chunk,
                                },
                            ));
                        }

                        if let Some(item) = buffer.pop_front() {
                            let mut bytes = Vec::new();
                            bytes.extend_from_slice(b",");
                            match serde_json::to_vec(&item) {
                                Ok(json) => {
                                    bytes.extend(json);
                                    return Some((
                                        Ok(Bytes::from(bytes)),
                                        ChunkState::StreamingItems {
                                            stream,
                                            buffer,
                                            first_chunk,
                                        },
                                    ));
                                }
                                Err(e) => {
                                    return Some((
                                        Err(std::io::Error::new(
                                            std::io::ErrorKind::Other,
                                            e.to_string(),
                                        )),
                                        ChunkState::Done,
                                    ));
                                }
                            }
                        }

                        match stream.next().await {
                            Some(Ok(query_result)) => {
                                let items = query_result_to_items(query_result);
                                buffer.extend(items);
                                if let Some(item) = buffer.pop_front() {
                                    let mut bytes = Vec::new();
                                    bytes.extend_from_slice(b",");
                                    match serde_json::to_vec(&item) {
                                        Ok(json) => {
                                            bytes.extend(json);
                                            return Some((
                                                Ok(Bytes::from(bytes)),
                                                ChunkState::StreamingItems {
                                                    stream,
                                                    buffer,
                                                    first_chunk,
                                                },
                                            ));
                                        }
                                        Err(e) => {
                                            return Some((
                                                Err(std::io::Error::new(
                                                    std::io::ErrorKind::Other,
                                                    e.to_string(),
                                                )),
                                                ChunkState::Done,
                                            ));
                                        }
                                    }
                                }
                                Some((
                                    Ok(Bytes::new()),
                                    ChunkState::StreamingItems {
                                        stream,
                                        buffer,
                                        first_chunk,
                                    },
                                ))
                            }
                            Some(Err(e)) => Some((
                                Err(std::io::Error::new(
                                    std::io::ErrorKind::Other,
                                    e.to_string(),
                                )),
                                ChunkState::Done,
                            )),
                            None => Some((
                                Ok(Bytes::from_static(b"]}}")),
                                ChunkState::Done,
                            )),
                        }
                    }
                    ChunkState::Done => None,
                }
            });

            let stream = stream.filter(|v| {
                let keep = match v {
                    Ok(b) => !b.is_empty(),
                    Err(_) => true,
                };
                async move { keep }
            });

            let body = axum::body::Body::from_stream(stream);

            axum::http::Response::builder()
                .status(StatusCode::OK)
                .header("Content-Type", "application/json")
                .header("Transfer-Encoding", "chunked")
                .body(body)
                .unwrap()
        }
        Err(e) => {
            let response = QueryResponse::execution_error(e.to_string());
            let json = serde_json::to_vec(&response).unwrap();
            json_response(json)
        }
    }
}

fn json_response(data: Vec<u8>) -> axum::http::Response<axum::body::Body> {
    axum::http::Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "application/json")
        .body(axum::body::Body::from(data))
        .unwrap()
}

fn query_result_to_items(result: QueryResult) -> Vec<ResultItem> {
    match result {
        QueryResult::Vector(vector) => vector
            .data
            .into_iter()
            .map(|s| ResultItem {
                metric: s.labels.0.into_iter().map(|l| (l.name, l.value)).collect(),
                values: vec![(s.timestamp, s.value)],
                value: Some((s.timestamp, s.value)),
            })
            .collect(),
        QueryResult::Matrix(matrix) => matrix
            .data
            .into_iter()
            .map(|ts| ResultItem {
                metric: ts.labels.0.into_iter().map(|l| (l.name, l.value)).collect(),
                values: ts.values.into_iter().collect(),
                value: None,
            })
            .collect(),
        QueryResult::Scalar(scalar) => vec![ResultItem {
            metric: std::collections::HashMap::new(),
            values: vec![(scalar.timestamp, scalar.value)],
            value: Some((scalar.timestamp, scalar.value)),
        }],
        QueryResult::String(s) => vec![ResultItem {
            metric: std::collections::HashMap::new(),
            values: vec![(s.timestamp, 0.0)],
            value: None,
        }],
    }
}

#[derive(Debug, Deserialize)]
pub struct QueryRangeParams {
    pub query: String,
    pub start: String,
    pub end: String,
    pub step: String,
    pub timeout: Option<String>,
}

fn parse_query_range_params(params: QueryRangeParams) -> Result<QueryRangeRequest> {
    let start = parse_timestamp(&params.start)?;
    let end = parse_timestamp(&params.end)?;
    let step = parse_duration(&params.step)?;

    let timeout = params.timeout.as_deref().and_then(|s| s.parse::<u64>().ok());

    let mut request = QueryRangeRequest::new(params.query, start, end, step);
    if let Some(t) = timeout {
        request = request.with_timeout(t);
    }

    Ok(request)
}

fn parse_timestamp(s: &str) -> Result<Timestamp> {
    if let Ok(f) = s.parse::<f64>() {
        return Ok((f * 1_000_000_000.0) as i64);
    }

    Err(common::TsdbError::query_error(format!(
        "invalid timestamp: {}",
        s
    )))
}

fn parse_duration(s: &str) -> Result<i64> {
    if let Ok(f) = s.parse::<f64>() {
        return Ok((f * 1_000_000_000.0) as i64);
    }

    promql_parser::parse_duration_nanos(s)
        .map_err(|e| common::TsdbError::query_error(format!("invalid duration: {}", e)))
}

pub fn routes(state: AppState) -> axum::Router {
    use axum::routing::get;

    axum::Router::new()
        .route("/api/v1/query", get(query_range))
        .route("/api/v1/query_range", get(query_range))
        .route("/api/v1/query_range/chunked", get(query_range_chunked))
        .with_state(state)
}
