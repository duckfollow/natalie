use semver::Version;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::time::Duration;

const RELEASES_API: &str = "https://api.github.com/repos/duckfollow/natalie/releases?per_page=100";
const LATEST_RELEASE_API: &str = "https://api.github.com/repos/duckfollow/natalie/releases/latest";
const RELEASES_PAGE: &str = "https://github.com/duckfollow/natalie/releases";
const RELEASE_PREFIX: &str = "https://github.com/duckfollow/natalie/releases/tag/";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    #[serde(default)]
    body: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableUpdate {
    version: String,
    url: String,
    notes: String,
}
fn newest_release(current: &Version, releases: Vec<Release>) -> Option<AvailableUpdate> {
    releases
        .into_iter()
        .filter_map(|release| {
            if release.draft {
                return None;
            }
            let version = Version::parse(
                release
                    .tag_name
                    .strip_prefix('v')
                    .unwrap_or(&release.tag_name),
            )
            .ok()?;
            if (current.pre.is_empty() && (release.prerelease || !version.pre.is_empty()))
                || version.cmp_precedence(current).is_le()
            {
                return None;
            }
            Some((version, release.tag_name, release.body.unwrap_or_default()))
        })
        .max_by(|a, b| a.0.cmp_precedence(&b.0))
        .map(|(version, tag, notes)| AvailableUpdate {
            version: version.to_string(),
            url: format!("{RELEASE_PREFIX}{tag}"),
            notes,
        })
}
#[tauri::command]
pub async fn check_for_updates(app: tauri::AppHandle) -> Result<Option<AvailableUpdate>, String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("Natalie/{}", app.package_info().version))
        .https_only(true)
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| "Could not prepare update check.")?;
    let latest_client = client.clone();
    let latest_request = tauri::async_runtime::spawn(async move {
        fetch_releases::<Release>(&latest_client, LATEST_RELEASE_API).await
    });
    let releases = fetch_releases::<Vec<Release>>(&client, RELEASES_API).await;
    let latest = latest_request
        .await
        .map_err(|_| "Could not check the latest release.".to_owned())
        .and_then(|result| result);
    select_update(&app.package_info().version, releases, latest)
}

fn select_update(
    current: &Version,
    releases: Result<Vec<Release>, String>,
    latest: Result<Release, String>,
) -> Result<Option<AvailableUpdate>, String> {
    let (mut candidates, list_error) = match releases {
        Ok(releases) => (releases, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    let latest_error = match latest {
        Ok(release) => {
            candidates.push(release);
            None
        }
        Err(error) => Some(error),
    };
    let update = newest_release(current, candidates);
    match (update, latest_error.or(list_error)) {
        (None, Some(error)) => Err(error),
        (update, _) => Ok(update),
    }
}

async fn fetch_releases<T: DeserializeOwned>(
    client: &reqwest::Client,
    endpoint: &str,
) -> Result<T, String> {
    let mut response = client
        .get(endpoint)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| {
            "Could not check for updates. Check your internet connection and try again."
        })?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("Releases are unavailable. The repository must be public to check without a GitHub token.".into());
    }
    if response.status() == reqwest::StatusCode::FORBIDDEN
        || response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
    {
        return Err("GitHub is limiting update checks. Please try again later.".into());
    }
    if !response.status().is_success() {
        return Err("GitHub could not provide release information. Please try again later.".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Update response was interrupted.")?
    {
        if bytes.len() + chunk.len() > 4 * 1024 * 1024 {
            return Err("Release information is too large.".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes)
        .map_err(|_| "GitHub returned invalid release information.".into())
}
#[tauri::command]
pub async fn open_release_page(app: tauri::AppHandle, url: Option<String>) -> Result<(), String> {
    let Some(url) = url else {
        return open_browser(RELEASES_PAGE.into()).await;
    };
    let tag = url
        .strip_prefix(RELEASE_PREFIX)
        .ok_or("Invalid release URL.")?;
    if Version::parse(tag.strip_prefix('v').unwrap_or(tag)).is_err() {
        return Err("Invalid release version.".into());
    }
    open_browser(url).await?;
    app.exit(0);
    Ok(())
}
#[tauri::command]
pub async fn open_related_project(project: String) -> Result<(), String> {
    let url = match project.as_str() {
        "dum-e" => "https://github.com/duckfollow/dum-e",
        "ultron" => "https://github.com/duckfollow/ultron",
        "u" => "https://github.com/duckfollow/u",
        _ => return Err("Unknown project.".into()),
    };
    open_browser(url.into())
        .await
        .map_err(|_| "Could not open the project in your browser.".into())
}
#[tauri::command]
pub async fn open_token_setup(provider: String) -> Result<(), String> {
    let url = match provider.as_str() {
        "github" => "https://github.com/settings/personal-access-tokens",
        "bitbucket" => "https://id.atlassian.com/manage-profile/security/api-tokens",
        _ => return Err("Unknown Git provider.".into()),
    };
    open_browser(url.into())
        .await
        .map_err(|_| "Could not open token settings in your browser.".into())
}
async fn open_browser(url: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "macos")]
        let status = std::process::Command::new("open").arg(&url).status();
        #[cfg(target_os = "windows")]
        let status = std::process::Command::new("rundll32")
            .arg("url.dll,FileProtocolHandler")
            .arg(&url)
            .status();
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let status = std::process::Command::new("xdg-open").arg(&url).status();
        match status {
            Ok(status) if status.success() => Ok(()),
            _ => Err("Could not open the release page in your browser.".into()),
        }
    })
    .await
    .map_err(|_| "Could not open browser.")?
}

#[cfg(test)]
mod tests {
    use super::*;
    fn release(tag: &str, prerelease: bool, draft: bool) -> Release {
        Release {
            tag_name: tag.into(),
            body: None,
            prerelease,
            draft,
        }
    }
    #[test]
    fn latest_release_fills_gaps_in_the_list_for_stable_and_preview_builds() {
        let stable = Version::parse("0.1.20").unwrap();
        let preview = Version::parse("0.1.21-beta.1").unwrap();
        for (current, expected) in [(&stable, "0.1.21"), (&preview, "0.1.22-beta.1")] {
            let update = select_update(
                current,
                Ok(vec![
                    release("v0.1.19", false, false),
                    release("v0.1.22-beta.1", true, false),
                ]),
                Ok(release("v0.1.21", false, false)),
            )
            .unwrap()
            .unwrap();
            assert_eq!(update.version, expected);
        }
    }

    #[test]
    fn partial_api_failure_can_find_an_update_but_cannot_confirm_up_to_date() {
        let current = Version::parse("0.1.20").unwrap();
        let update = select_update(
            &current,
            Err("List unavailable".into()),
            Ok(release("v0.1.21", false, false)),
        )
        .unwrap()
        .unwrap();
        assert_eq!(update.version, "0.1.21");

        let result = select_update(
            &current,
            Ok(vec![release("v0.1.19", false, false)]),
            Err("Latest unavailable".into()),
        );
        assert!(matches!(result, Err(error) if error == "Latest unavailable"));
    }

    #[test]
    fn stable_skips_previews_drafts_invalid_and_build_metadata() {
        let current = Version::parse("1.0.0").unwrap();
        let result = newest_release(
            &current,
            vec![
                release("v1.0.0+build2", false, false),
                release("v2.0.0-alpha.1", true, false),
                release("v3.0.0", false, true),
                release("bad", false, false),
            ],
        );
        assert!(result.is_none());
        let result = newest_release(
            &current,
            vec![
                release("v1.2.0", false, false),
                release("v1.10.0", false, false),
            ],
        )
        .unwrap();
        assert_eq!(result.version, "1.10.0");
        assert_eq!(result.url, format!("{RELEASE_PREFIX}v1.10.0"));
    }
    #[test]
    fn release_notes_are_preserved_and_optional_in_github_response() {
        let release: Release = serde_json::from_str(
            r###"{"tag_name":"v1.1.0","draft":false,"prerelease":false,"body":"## New features\n- Updates UI"}"###,
        ).unwrap();
        let update = newest_release(&Version::parse("1.0.0").unwrap(), vec![release]).unwrap();
        assert_eq!(update.notes, "## New features\n- Updates UI");
        let without_notes: Release =
            serde_json::from_str(r###"{"tag_name":"v1.1.0","draft":false,"prerelease":false}"###)
                .unwrap();
        assert!(without_notes.body.is_none());
        let null_notes: Release = serde_json::from_str(
            r#"{"tag_name":"v1.1.0","draft":false,"prerelease":false,"body":null}"#,
        )
        .unwrap();
        assert!(null_notes.body.is_none());
    }
    #[test]
    fn preview_builds_receive_newer_previews_and_stable() {
        let current = Version::parse("0.1.0-alpha.2").unwrap();
        let result = newest_release(
            &current,
            vec![
                release("v0.1.0-alpha.1", true, false),
                release("v0.1.0-alpha.10", true, false),
            ],
        )
        .unwrap();
        assert_eq!(result.version, "0.1.0-alpha.10");
        assert_eq!(
            newest_release(&current, vec![release("v0.1.0", false, false)])
                .unwrap()
                .version,
            "0.1.0"
        );
    }
}
