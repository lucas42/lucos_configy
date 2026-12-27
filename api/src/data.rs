use serde_yaml_ng;
use serde::{Serialize, Deserialize, Deserializer};
use serde_json::Value;
use std::collections::HashMap;
use std::vec::Vec;
use std::path::Path;

fn default_true() -> bool { true }
fn default_full_snapshot() -> String { "full-snapshot".to_string() }

/// Custom deserializer that rejects port 0 (valid TCP ports are 1–65535).
fn validate_port<'de, D>(deserializer: D) -> Result<u16, D::Error>
where
	D: Deserializer<'de>,
{
	let port = u16::deserialize(deserializer)?;
	if port == 0 {
		return Err(serde::de::Error::custom("port must be between 1 and 65535 (got 0)"));
	}
	Ok(port)
}

/// Network protocol for a public port declaration.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
	Tcp,
	Udp,
}

/// A single public port entry on a system.
#[derive(Serialize, Deserialize, Clone)]
pub struct PublicPort {
	/// TCP/UDP port number (1–65535).
	#[serde(deserialize_with = "validate_port")]
	pub port: u16,
	/// Network protocol: "tcp" or "udp".
	pub protocol: Protocol,
	/// Human-readable description of what this port is used for.
	pub purpose: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct System {
	pub id: Option<String>, // This is optional because the raw yaml specifies it as than key, rather than as an attribute
	pub domain: Option<String>,
	pub http_port: Option<u16>, // TCP ports are 16-bit integers
	#[serde(default)]
	pub hosts: Vec<String>,
	#[serde(rename = "unsupervisedAgentCode", default)]
	pub unsupervised_agent_code: bool,
	/// Semantic names of extra reviewers every PR on this repo requires (lucos ADR-0013).
	#[serde(rename = "additionalReviewers", default)]
	pub additional_reviewers: Vec<String>,
	/// Ports that are publicly reachable on this system's host.
	/// Used by lucos_firewall to generate iptables rules.
	#[serde(default)]
	pub public_ports: Vec<PublicPort>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Volume {
	pub id: Option<String>, // This is optional because the raw yaml specifies it as than key, rather than as an attribute
	pub description: Option<String>,
	pub recreate_effort: Option<String>,
	#[serde(default)]
	pub skip_backup: bool,
	#[serde(default)]
	pub skip_backup_on_hosts: Vec<String>,
	// Which backup mechanism lucos_backups uses for this volume.
	// "full-snapshot" (the default, owned here in configy) = the daily full
	// tar+scp; "incremental" opts into rsync --link-dest hardlink-rotated
	// snapshots (ADR-0002 in lucos_backups). A per-volume opt-in, not an estate
	// default. Always serialised with an explicit value so consumers never have
	// to know the default themselves.
	#[serde(default = "default_full_snapshot")]
	pub backup_strategy: String,
	// Whether lucos_backups pauses the containers writing to this volume while it
	// copies it, so the copy is one point in time rather than a smear (lucos_backups#344).
	#[serde(default)]
	pub pause_during_backup: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Host {
	pub id: Option<String>, // This is optional because the raw yaml specifies it as than key, rather than as an attribute
	pub domain: Option<String>,
	pub ipv4: Option<String>, // The primary IPv4 address for this host
	pub ipv6: Option<String>, // The primary IPv6 address for this host
	pub ipv4_nat: Option<String>, // An IPv4 address that may forward ports to the host.  For use from legacy networks which don't support IPv6.
	#[serde(default)]
	pub serves_http: bool,
	pub ssh_gateway: Option<String>,   // hostname of a host to use as ProxyJump when connecting
	pub backup_root: Option<String>,   // backup storage root path; lucos_backups defaults to /srv/backups/
	#[serde(default)]
	pub is_storage_only: bool,         // skip this host from the backup source loop in lucos_backups
	pub shell_flavour: Option<String>, // "gnu" (default) or "busybox"
	pub backup_max_count: Option<u32>, // max copies lucos_backups retains of each individual backup stored on this host (not a host-wide total)
	#[serde(default = "default_true")]
	pub can_reach_external_services: bool, // whether this host can wget/curl from public HTTPS (e.g. GitHub codeload); defaults true
	#[serde(default)]
	pub firewall_enforce: bool, // whether lucos_firewall is in enforce mode on this host (false = dry-run); defaults false
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Component {
	pub id: Option<String>, // This is optional because the raw yaml specifies it as than key, rather than as an attribute
	#[serde(rename = "unsupervisedAgentCode", default)]
	pub unsupervised_agent_code: bool,
	/// Semantic names of extra reviewers every PR on this repo requires (lucos ADR-0013).
	#[serde(rename = "additionalReviewers", default)]
	pub additional_reviewers: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Script {
	pub id: Option<String>, // This is optional because the raw yaml specifies it as than key, rather than as an attribute
	#[serde(rename = "unsupervisedAgentCode", default)]
	pub unsupervised_agent_code: bool,
	/// Semantic names of extra reviewers every PR on this repo requires (lucos ADR-0013).
	#[serde(rename = "additionalReviewers", default)]
	pub additional_reviewers: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum DomainMode {
	System,
	Proxy,
	Redirect,
}

/// An entry in domains.yaml: a routed domain which isn't a system's HTTP backend.
#[derive(Deserialize)]
struct DomainEntry {
	mode: DomainMode,
	host: String,
	target: Option<String>,
}

/// A routed domain, whether it comes from systems.yaml or domains.yaml.
#[derive(Serialize, Clone)]
pub struct Domain {
	pub domain: String,
	pub mode: DomainMode,
	pub host: Option<String>,
	pub target: Option<String>, // Only for proxy and redirect modes
	pub system: Option<String>, // Only for system mode
	pub http_port: Option<u16>, // Only for system mode
}

// The format of data to expose publically
pub struct Data {
	systems: Vec<System>,
	volumes: Vec<Volume>,
	hosts: Vec<Host>,
	components: Vec<Component>,
	scripts: Vec<Script>,
	non_system_domains: Vec<Domain>,
}


impl Data {
	pub fn from_dir<P: AsRef<Path>>(path: P) -> Result<Data, Box<dyn std::error::Error>> {
		let mut data = Data {
			systems: vec![],
			volumes: vec![],
			hosts: vec![],
			components: vec![],
			scripts: vec![],
			non_system_domains: vec![],
		};
		let systems_file = std::fs::File::open(path.as_ref().join("systems.yaml"))?;
		let mut raw_systems: HashMap<String, System> = serde_yaml_ng::from_reader(systems_file)?;
		for (id, system) in raw_systems.iter_mut() {
			system.id = Some(id.to_string());
			data.systems.push(system.clone());
		}
		data.systems.sort_by(|d1, d2| d1.id.cmp(&d2.id));

		let volumes_file = std::fs::File::open(path.as_ref().join("volumes.yaml"))?;
		let mut raw_volumes: HashMap<String, Volume> = serde_yaml_ng::from_reader(volumes_file)?;
		for (id, volume) in raw_volumes.iter_mut() {
			volume.id = Some(id.to_string());
			data.volumes.push(volume.clone());
		}
		data.volumes.sort_by(|d1, d2| d1.id.cmp(&d2.id));

		let hosts_file = std::fs::File::open(path.as_ref().join("hosts.yaml"))?;
		let mut raw_hosts: HashMap<String, Host> = serde_yaml_ng::from_reader(hosts_file)?;
		for (id, host) in raw_hosts.iter_mut() {
			host.id = Some(id.to_string());
			data.hosts.push(host.clone());
		}
		data.hosts.sort_by(|d1, d2| d1.id.cmp(&d2.id));

		let components_file = std::fs::File::open(path.as_ref().join("components.yaml"))?;
		let mut raw_components: HashMap<String, Component> = serde_yaml_ng::from_reader(components_file)?;
		for (id, component) in raw_components.iter_mut() {
			component.id = Some(id.to_string());
			data.components.push(component.clone());
		}
		data.components.sort_by(|d1, d2| d1.id.cmp(&d2.id));

		let scripts_file = std::fs::File::open(path.as_ref().join("scripts.yaml"))?;
		let mut raw_scripts: HashMap<String, Script> = serde_yaml_ng::from_reader(scripts_file)?;
		for (id, script) in raw_scripts.iter_mut() {
			script.id = Some(id.to_string());
			data.scripts.push(script.clone());
		}
		data.scripts.sort_by(|d1, d2| d1.id.cmp(&d2.id));

		let domains_file = std::fs::File::open(path.as_ref().join("domains.yaml"))?;
		let raw_domains: HashMap<String, DomainEntry> = serde_yaml_ng::from_reader(domains_file)?;
		for (domain, entry) in raw_domains {
			data.non_system_domains.push(Domain {
				domain,
				mode: entry.mode,
				host: Some(entry.host),
				target: entry.target,
				system: None,
				http_port: None,
			});
		}
		data.non_system_domains.sort_by(|d1, d2| d1.domain.cmp(&d2.domain));

		Ok(data)
	}
	pub fn system_count(&self) -> usize {
		self.systems.len()
	}
	pub fn volume_count(&self) -> usize {
		self.volumes.len()
	}
	pub fn host_count(&self) -> usize {
		self.hosts.len()
	}
	pub fn component_count(&self) -> usize {
		self.components.len()
	}
	pub fn script_count(&self) -> usize {
		self.scripts.len()
	}
	pub fn get_systems(&self) -> Vec<System> {
		self.systems.clone()
	}
	pub fn get_systems_filtered<P>(&self, predicate: P) -> Vec<System>
	where
		P: Fn(&System) -> bool,
	{
		self.get_systems()
			.into_iter()
			.filter(predicate)
			.collect()
	}
	pub fn get_volumes(&self) -> Vec<Volume> {
		self.volumes.clone()
	}
	pub fn get_hosts(&self) -> Vec<Host> {
		self.hosts.clone()
	}
	pub fn get_hosts_filtered<P>(&self, predicate: P) -> Vec<Host>
	where
		P: Fn(&Host) -> bool,
	{
		self.get_hosts()
			.into_iter()
			.filter(predicate)
			.collect()
	}
	/// Look up a single host by id, returning its config as a JSON Value, or `None` if not found.
	pub fn get_host(&self, id: &str) -> Option<Value> {
		self.hosts.iter().find(|h| h.id.as_deref() == Some(id))
			.map(|h| serde_json::to_value(h).unwrap())
	}
	pub fn get_components(&self) -> Vec<Component> {
		self.components.clone()
	}
	pub fn get_scripts(&self) -> Vec<Script> {
		self.scripts.clone()
	}

	/// The domains declared in domains.yaml only.
	pub fn get_non_system_domains(&self) -> Vec<Domain> {
		self.non_system_domains.clone()
	}
	/// Every routed domain: those of systems, plus those in domains.yaml.
	pub fn get_domains(&self) -> Vec<Domain> {
		let system_domains = self.systems.iter().filter_map(|system| {
			Some(Domain {
				domain: system.domain.clone()?,
				mode: DomainMode::System,
				host: system.hosts.first().cloned(), // Validation limits systems with a domain to one host
				target: None,
				system: system.id.clone(),
				http_port: system.http_port,
			})
		});
		let mut domains: Vec<Domain> = system_domains.chain(self.get_non_system_domains()).collect();
		domains.sort_by(|d1, d2| d1.domain.cmp(&d2.domain));
		domains
	}

	/// Look up a repository by id across systems, components, and scripts.
	/// Returns the item serialised as a JSON Value with an additional `type` field,
	/// or `None` if no match is found.
	pub fn get_repository(&self, id: &str) -> Option<Value> {
		if let Some(system) = self.systems.iter().find(|s| s.id.as_deref() == Some(id)) {
			let mut value = serde_json::to_value(system).unwrap();
			if let Value::Object(ref mut map) = value {
				map.insert("type".to_string(), Value::String("system".to_string()));
			}
			return Some(value);
		}
		if let Some(component) = self.components.iter().find(|c| c.id.as_deref() == Some(id)) {
			let mut value = serde_json::to_value(component).unwrap();
			if let Value::Object(ref mut map) = value {
				map.insert("type".to_string(), Value::String("component".to_string()));
			}
			return Some(value);
		}
		if let Some(script) = self.scripts.iter().find(|s| s.id.as_deref() == Some(id)) {
			let mut value = serde_json::to_value(script).unwrap();
			if let Value::Object(ref mut map) = value {
				map.insert("type".to_string(), Value::String("script".to_string()));
			}
			return Some(value);
		}
		None
	}

	/// Returns all repository ids (across systems, components, and scripts) as a Vec of (id, type) pairs.
	pub fn get_all_repository_ids(&self) -> Vec<(String, &'static str)> {
		let mut ids = Vec::new();
		for s in &self.systems {
			if let Some(id) = &s.id {
				ids.push((id.clone(), "system"));
			}
		}
		for c in &self.components {
			if let Some(id) = &c.id {
				ids.push((id.clone(), "component"));
			}
		}
		for s in &self.scripts {
			if let Some(id) = &s.id {
				ids.push((id.clone(), "script"));
			}
		}
		ids
	}
}