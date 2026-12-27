use axum::{
	response::Redirect,
	routing::get,
	Router,
};
use std::sync::Arc;

pub fn app(arc_data: Arc<crate::data::Data>) -> Router {
	Router::new()
		.route("/all", get(crate::all::all))
		.route("/", get(Redirect::temporary("/systems")))
		.route("/_info", get(crate::info::controller))
		.route("/systems", get(crate::systems::all))
		.route("/systems/subdomain/{root_domain}", get(crate::systems::subdomain))
		.route("/systems/http", get(crate::systems::http))
		.route("/systems/host/{host}", get(crate::systems::host))
		.route("/systems/host/{host}/public-ports", get(crate::systems::host_public_ports))
		.route("/systems{*_subpath}", get(Redirect::temporary("/systems")))
		.route("/volumes", get(crate::volumes::all))
		.route("/volumes{*_subpath}", get(Redirect::temporary("/volumes")))
		.route("/hosts", get(crate::hosts::all))
		.route("/hosts/http", get(crate::hosts::http))
		.route("/hosts/{host}", get(crate::hosts::get))
		.route("/hosts{*_subpath}", get(Redirect::temporary("/hosts")))
		.route("/components", get(crate::components::all))
		.route("/components{*_subpath}", get(Redirect::temporary("/components")))
		.route("/scripts", get(crate::scripts::all))
		.route("/scripts{*_subpath}", get(Redirect::temporary("/scripts")))
		.route("/domains", get(crate::domains::all))
		.route("/domains/subdomain/{root_domain}", get(crate::domains::subdomain))
		.route("/domains/host/{host}", get(crate::domains::host))
		.route("/domains{*_subpath}", get(Redirect::temporary("/domains")))
		.route("/repositories/{id}", get(crate::repositories::get))
		.with_state(arc_data)
}
