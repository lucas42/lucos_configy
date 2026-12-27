use std::sync::Arc;
use axum::{
	extract::{Query, Path, State},
	response::Response,
	http::header::HeaderMap,
};
use serde::Serialize;
use crate::conneg::negotiate_response;

#[derive(Serialize, Clone)]
struct DomainWithSubdomain {
	#[serde(flatten)]
	domain: crate::data::Domain,
	subdomain: Option<String>,
}

pub async fn all(
	State(data): State<Arc<crate::data::Data>>,
	headers: HeaderMap,
	params: Query<crate::conneg::Params>,
) -> Response {
	negotiate_response(&headers, params, data.get_domains())
}

pub async fn host(
	Path(host): Path<String>,
	State(data): State<Arc<crate::data::Data>>,
	headers: HeaderMap,
	params: Query<crate::conneg::Params>,
) -> Response {
	let domains_on_host: Vec<crate::data::Domain> = data.get_domains()
		.into_iter()
		.filter(|domain| domain.host.as_ref() == Some(&host))
		.collect();
	negotiate_response(&headers, params, domains_on_host)
}

pub async fn subdomain(
	Path(root_domain): Path<String>,
	State(data): State<Arc<crate::data::Data>>,
	headers: HeaderMap,
	params: Query<crate::conneg::Params>,
) -> Response {
	let suffix = format!(".{root_domain}");
	let domains: Vec<DomainWithSubdomain> = data.get_domains()
		.into_iter()
		.filter(|domain| domain.domain == root_domain || domain.domain.ends_with(&suffix))
		.map(|domain| {
			let subdomain = domain.domain.strip_suffix(&suffix).map(str::to_string);
			DomainWithSubdomain { domain, subdomain }
		})
		.collect();
	negotiate_response(&headers, params, domains)
}
