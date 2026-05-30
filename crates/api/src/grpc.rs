use common::{Result, Timestamp};

#[derive(Clone, prost::Message)]
pub struct QueryRequestProto {
    #[prost(string, tag = "1")]
    pub query: String,

    #[prost(int64, optional, tag = "2")]
    pub time: Option<i64>,

    #[prost(int64, optional, tag = "3")]
    pub timeout_ms: Option<i64>,
}

#[derive(Clone, prost::Message)]
pub struct QueryRangeRequestProto {
    #[prost(string, tag = "1")]
    pub query: String,

    #[prost(int64, tag = "2")]
    pub start: i64,

    #[prost(int64, tag = "3")]
    pub end: i64,

    #[prost(int64, tag = "4")]
    pub step: i64,

    #[prost(int64, optional, tag = "5")]
    pub timeout_ms: Option<i64>,
}

#[derive(Clone, prost::Message)]
pub struct QueryResponseProto {
    #[prost(string, tag = "1")]
    pub status: String,

    #[prost(message, optional, tag = "2")]
    pub data: Option<QueryResultDataProto>,

    #[prost(string, optional, tag = "3")]
    pub error: Option<String>,

    #[prost(string, optional, tag = "4")]
    pub error_type: Option<String>,
}

#[derive(Clone, prost::Message)]
pub struct QueryResultDataProto {
    #[prost(string, tag = "1")]
    pub result_type: String,

    #[prost(message, repeated, tag = "2")]
    pub result: Vec<ResultItemProto>,
}

#[derive(Clone, prost::Message)]
pub struct ResultItemProto {
    #[prost(map = "string, string", tag = "1")]
    pub metric: std::collections::HashMap<String, String>,

    #[prost(message, repeated, tag = "2")]
    pub values: Vec<SamplePairProto>,
}

#[derive(Clone, prost::Message)]
pub struct SamplePairProto {
    #[prost(int64, tag = "1")]
    pub timestamp: i64,

    #[prost(double, tag = "2")]
    pub value: f64,
}

#[derive(Clone, prost::Message)]
pub struct WriteRequestProto {
    #[prost(message, repeated, tag = "1")]
    pub timeseries: Vec<TimeSeriesProto>,
}

#[derive(Clone, prost::Message)]
pub struct TimeSeriesProto {
    #[prost(message, repeated, tag = "1")]
    pub labels: Vec<LabelProto>,

    #[prost(message, repeated, tag = "2")]
    pub samples: Vec<SampleProto>,
}

#[derive(Clone, prost::Message)]
pub struct LabelProto {
    #[prost(string, tag = "1")]
    pub name: String,

    #[prost(string, tag = "2")]
    pub value: String,
}

#[derive(Clone, prost::Message)]
pub struct SampleProto {
    #[prost(int64, tag = "1")]
    pub timestamp: i64,

    #[prost(double, tag = "2")]
    pub value: f64,
}

#[derive(Clone, prost::Message)]
pub struct WriteResponseProto {
    #[prost(bool, tag = "1")]
    pub success: bool,

    #[prost(int64, tag = "2")]
    pub written: i64,
}

#[derive(Clone, prost::Message)]
pub struct ClusterInfoRequestProto {}

#[derive(Clone, prost::Message)]
pub struct ClusterInfoResponseProto {
    #[prost(string, tag = "1")]
    pub cluster_id: String,

    #[prost(message, repeated, tag = "2")]
    pub nodes: Vec<NodeInfoProto>,
}

#[derive(Clone, prost::Message)]
pub struct NodeInfoProto {
    #[prost(string, tag = "1")]
    pub node_id: String,

    #[prost(string, tag = "2")]
    pub address: String,

    #[prost(string, tag = "3")]
    pub status: String,

    #[prost(string, tag = "4")]
    pub role: String,
}
