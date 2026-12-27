use lucos_configy_api::data::{Data, DomainMode};
use std::path::{Path, PathBuf};
use serde_yaml_ng::Value;

fn config_dir() -> PathBuf {
	let config_path = Path::new("..").join("config");
	if config_path.exists() {
		config_path
	} else {
		Path::new("config").to_path_buf()
	}
}

fn load_test_data() -> Data {
	Data::from_dir(&config_dir()).expect("Failed to load config")
}

#[test]
fn validate_config_files() {
	let data = load_test_data();

	println!("Successfully loaded config:");
	println!("  Systems: {}", data.system_count());
	println!("  Volumes: {}", data.volume_count());
	println!("  Hosts: {}", data.host_count());
	println!("  Components: {}", data.component_count());
	println!("  Scripts: {}", data.script_count());

	// Basic sanity checks
	assert!(data.system_count() > 0, "No systems found in config");
	assert!(data.host_count() > 0, "No hosts found in config");

	// A system with a domain must have at most one host, to prevent silent DNS misconfiguration
	for system in data.get_systems() {
		if system.domain.is_some() {
			assert!(
				system.hosts.len() <= 1,
				"System with domain must have at most one host, but has {}: {:?}",
				system.hosts.len(),
				system.domain
			);
		}
	}
}

#[test]
fn repository_ids_are_unique_across_types() {
	let data = load_test_data();
	let ids = data.get_all_repository_ids();

	let mut seen: std::collections::HashMap<String, &str> = std::collections::HashMap::new();
	for (id, repo_type) in &ids {
		if let Some(existing_type) = seen.get(id.as_str()) {
			panic!(
				"Repository id {:?} appears in both {:?} and {:?}",
				id, existing_type, repo_type
			);
		}
		seen.insert(id.clone(), repo_type);
	}
}

/// Recognised `recreate_effort` ids. The canonical source of truth for this set
/// is `lucos_backups/src/effort_labels.yaml` — lucos_backups looks each volume's
/// `recreate_effort` up against it unguarded, so an unrecognised (or missing)
/// value crashes host-tracking for an entire host in production. This is a
/// deliberate duplication: if lucos_backups ever adds or renames an effort label,
/// this constant must be updated in lockstep. See lucas42/lucos_configy#221.
const RECOGNISED_EFFORTS: [&str; 7] = [
	"small",
	"considerable",
	"huge",
	"automatic",
	"tolerable",
	"remote",
	"unknown",
];

#[test]
fn recreate_effort_is_present_and_recognised() {
	let data = load_test_data();

	for volume in data.get_volumes() {
		let id = volume.id.as_deref().unwrap_or("<unknown>");
		match &volume.recreate_effort {
			None => panic!(
				"Volume {:?} is missing recreate_effort; it must be one of {:?}",
				id, RECOGNISED_EFFORTS
			),
			Some(effort) => assert!(
				RECOGNISED_EFFORTS.contains(&effort.as_str()),
				"Volume {:?} has unrecognised recreate_effort {:?}; it must be one of {:?}",
				id, effort, RECOGNISED_EFFORTS
			),
		}
	}
}

/// Recognised `backup_strategy` ids. The canonical source of truth is
/// `lucos_backups` (ADR-0002), which selects a backup mechanism per volume from
/// this field. The field defaults to `full-snapshot` in configy (so the API
/// always serves an explicit value), but a value `lucos_backups` doesn't
/// recognise would silently fall back to full-snapshot — quietly defeating the
/// opt-in — so guard it here the same way `recreate_effort` is guarded. If
/// lucos_backups adds a new strategy, update this constant in lockstep.
const RECOGNISED_BACKUP_STRATEGIES: [&str; 2] = [
	"full-snapshot",
	"incremental",
];

#[test]
fn backup_strategy_is_recognised() {
	let data = load_test_data();

	for volume in data.get_volumes() {
		let id = volume.id.as_deref().unwrap_or("<unknown>");
		assert!(
			RECOGNISED_BACKUP_STRATEGIES.contains(&volume.backup_strategy.as_str()),
			"Volume {:?} has unrecognised backup_strategy {:?}; it must be one of {:?}",
			id, volume.backup_strategy, RECOGNISED_BACKUP_STRATEGIES
		);
	}
}

/// lucos_backups only pauses writers around the fast local copy of a `full-snapshot`
/// volume. An `incremental` volume rsyncs straight from the live volume across the WAN,
/// so pausing it would freeze its writers for the whole transfer — lucos_backups
/// refuses the combination at runtime (#344); fail it here, before it deploys.
#[test]
fn pause_during_backup_is_not_combined_with_incremental() {
	let data = load_test_data();

	for volume in data.get_volumes() {
		let id = volume.id.as_deref().unwrap_or("<unknown>");
		assert!(
			!(volume.pause_during_backup && volume.backup_strategy == "incremental"),
			"Volume {:?} sets pause_during_backup: true with backup_strategy: incremental, which lucos_backups does not support",
			id
		);
	}
}

#[test]
fn config_files_are_sorted_alphabetically() {
	let config_files = ["systems.yaml", "volumes.yaml", "hosts.yaml", "components.yaml", "scripts.yaml", "domains.yaml"];

	for filename in &config_files {
		let file_path = config_dir().join(filename);
		let file = std::fs::File::open(&file_path)
			.unwrap_or_else(|e| panic!("Failed to open {:?}: {}", file_path, e));

		let value: Value = serde_yaml_ng::from_reader(file)
			.unwrap_or_else(|e| panic!("Failed to parse {:?}: {}", file_path, e));

		let mapping = value.as_mapping()
			.unwrap_or_else(|| panic!("{} is not a YAML mapping", filename));

		let keys: Vec<&str> = mapping.keys()
			.map(|k| k.as_str().unwrap_or_else(|| panic!("Non-string key in {}", filename)))
			.collect();

		let mut sorted_keys = keys.clone();
		sorted_keys.sort();

		assert_eq!(
			keys, sorted_keys,
			"{} keys are not in alphabetical order. Got: {:?}",
			filename, keys
		);
	}
}

/// The names the auto-merge workflow in lucas42/.github can map to an approver.
const RECOGNISED_REVIEWERS: [&str; 2] = [
	"lucos-security",
	"lucos-site-reliability",
];

#[test]
fn additional_reviewers_are_recognised() {
	let data = load_test_data();

	for (id, _) in data.get_all_repository_ids() {
		let repo = data.get_repository(&id).expect(&id);
		for reviewer in repo["additionalReviewers"].as_array().expect(&id) {
			assert!(
				RECOGNISED_REVIEWERS.iter().any(|name| reviewer == name),
				"Repository {:?} has unrecognised additional reviewer {}; it must be one of {:?}",
				id, reviewer, RECOGNISED_REVIEWERS
			);
		}
	}
}

/// Two entries for one domain would give the router conflicting server blocks.
#[test]
fn domains_are_unique_across_systems_and_domains_files() {
	let mut seen = std::collections::HashSet::new();
	for entry in load_test_data().get_domains() {
		assert!(
			seen.insert(entry.domain.to_ascii_lowercase()),
			"Domain {:?} is declared more than once across systems.yaml and domains.yaml",
			entry.domain
		);
	}
}

#[test]
fn domains_file_entries_have_an_absolute_target() {
	for entry in load_test_data().get_non_system_domains() {
		assert!(
			entry.mode != DomainMode::System,
			"Domain {:?} has mode system; system domains belong in systems.yaml",
			entry.domain
		);
		let target = entry.target.as_deref().unwrap_or_default();
		let authority = target.strip_prefix("https://").or_else(|| target.strip_prefix("http://"));
		assert!(
			authority.is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/')) && !target.contains(char::is_whitespace),
			"Domain {:?} needs a target which is an absolute http(s) URL, got {:?}",
			entry.domain, entry.target
		);
	}
}

#[test]
fn domain_hosts_exist() {
	let data = load_test_data();
	let hosts: Vec<String> = data.get_hosts().into_iter().filter_map(|host| host.id).collect();
	for entry in data.get_domains() {
		if let Some(host) = &entry.host {
			assert!(hosts.contains(host), "Domain {:?} has unknown host {:?}", entry.domain, host);
		}
	}
}
