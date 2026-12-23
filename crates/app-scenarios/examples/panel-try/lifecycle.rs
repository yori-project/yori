//! The life of any portable plugin, taken from its catalogue and what it
//! shows: installed, edited, updated, blocked and removed.
use super::*;

const INSTALL: &str = "Install approved release";
const REOPEN: &str = "Open approved release";
/// Asked whenever the plugin is still open.
const CLOSE_FIRST: &str = "Close and continue";
const TYPED: &str = "Write the release notes";

/// What one step of the fixture says about the plugin.
struct Release {
    name: String,
    version: String,
    digest: String,
    scopes: usize,
}

impl Release {
    fn listed(folder: &Path, step: &str) -> Result<Self> {
        let catalog: Value = serde_json::from_slice(&fs::read(folder.join(step).join("catalog.json"))?)?;
        let payload = catalog[0]["release"]["payload"].as_str().context("nothing listed")?;
        let manifest: Value = serde_json::from_str(payload)?;
        let text = |key: &str| Ok::<_, anyhow::Error>(manifest[key].as_str().context("incomplete manifest")?.into());
        let scopes = manifest["scopes"].as_array().context("incomplete manifest")?.len();
        Ok(Self { name: text("name")?, version: text("version")?, digest: text("digest")?, scopes })
    }
}

pub(crate) fn run(app: &AppSocket, _: u32, root: &Path) -> Result<()> {
    let out = std::env::current_dir()?.join("target/portable-lifecycle");
    fs::create_dir_all(&out)?;
    let folder = root.join(crate::FIXTURE);
    let first = Release::listed(&folder, "approved")?;
    let second = Release::listed(&folder, "updated")?;
    ensure!(first.digest != second.digest && first.version != second.version);
    let story = Story { app, root, folder, out };
    story.listed_only(&first)?;
    story.install(&first)?;
    story.failed_update(&first, &second)?;
    story.update(&second)?;
    story.block(&second)?;
    println!("{} {} to {} installed, updated, blocked and removed", first.name, first.version, second.version);
    Ok(())
}

struct Story<'a> {
    app: &'a AppSocket,
    root: &'a Path,
    folder: PathBuf,
    out: PathBuf,
}

impl Story<'_> {
    fn listed_only(&self, release: &Release) -> Result<()> {
        // The app opened Discover on the listed step. Writing its files again
        // could race the policy check that opening started.
        click(self.app, &release.name)?;
        self.shot("details")?;
        click(self.app, "Review release")?;
        wait(self.app, "Install anyway")?;
        self.shot("unapproved")
    }

    fn install(&self, release: &Release) -> Result<()> {
        self.refresh("approved")?;
        click(self.app, "Discover")?;
        click(self.app, &release.name)?;
        click(self.app, "Review release")?;
        let review = wait(self.app, INSTALL)?;
        ensure!(offered(&review).len() == release.scopes, "permissions differ from the manifest");
        self.shot("review")?;
        self.allow(|_| true)?;
        click(self.app, INSTALL)?;
        self.opened(release)?;
        // The first editor has focus, as it would for a person.
        self.app.type_text(TYPED)?;
        self.app.key("Enter")?;
        wait_for(self.app, |s| s["panel"]["turn"] == 1 && shows_typed(s))?;
        self.shot("installed")
    }

    /// An update that cannot be fetched whole leaves the installed one usable.
    fn failed_update(&self, old: &Release, new: &Release) -> Result<()> {
        self.refresh("updated")?;
        self.review_update(new)?;
        let requests = offered(&self.app.state()?);
        ensure!(requests.len() == new.scopes, "permissions differ from the manifest");
        ensure!(requests.iter().any(|label| label.ends_with("new request")) == (new.scopes > old.scopes));
        self.shot("review-update")?;
        let asset = self.folder.join(&new.digest);
        let whole = fs::read(&asset)?;
        fs::write(&asset, &whole[..whole.len() / 2])?;
        click(self.app, INSTALL)?;
        let kept = format!("Installed {} was kept · reopen it", old.version);
        wait(self.app, &kept)?;
        self.shot("failed-update")?;
        fs::write(asset, whole)?;
        click(self.app, &kept)?;
        wait(self.app, REOPEN)?;
        self.allow(|label| label.contains("saving on this device"))?;
        click(self.app, REOPEN)?;
        ensure!(shows_typed(&self.opened(old)?), "the kept release lost its contents");
        Ok(())
    }

    fn update(&self, release: &Release) -> Result<()> {
        self.refresh("updated")?;
        self.review_update(release)?;
        self.allow(|_| true)?;
        click(self.app, INSTALL)?;
        ensure!(shows_typed(&self.opened(release)?), "the update lost saved contents");
        self.shot("updated")
    }

    fn block(&self, release: &Release) -> Result<()> {
        self.refresh("blocked")?;
        click(self.app, "Installed")?;
        click(self.app, &release.name)?;
        let blocked = wait(self.app, "Blocked release")?;
        let opens = ["Review & open", "Review release", "Review update"];
        ensure!(!state::labels(&blocked).iter().any(|label| opens.contains(label)));
        self.shot("blocked")?;
        click(self.app, "Remove")?;
        click(self.app, CLOSE_FIRST)?;
        click(self.app, "Confirm removal")?;
        // The list is read again by itself.
        wait(self.app, "Discover")?;
        click(self.app, "Installed")?;
        wait_for(self.app, |s| !state::labels(s).contains(&release.name.as_str()))?;
        self.shot("removed")
    }

    fn refresh(&self, step: &str) -> Result<()> {
        crate::answer(&self.folder, step, self.root)?;
        let state = self.app.state()?;
        if state["tabs"].as_array().is_some_and(|tabs| tabs.iter().any(|tab| tab["kind"] == "settings")) {
            self.app.run("pane.close", &[])?;
        }
        // Opening the page refreshes it. Its tabs return with the answer.
        self.app.run("extensions.open", &[])?;
        wait(self.app, "Discover").map(drop)
    }

    fn review_update(&self, release: &Release) -> Result<()> {
        click(self.app, "Updates")?;
        click(self.app, &release.name)?;
        click(self.app, "Review update")?;
        click(self.app, CLOSE_FIRST)?;
        wait(self.app, INSTALL).map(drop)
    }

    fn opened(&self, release: &Release) -> Result<Value> {
        wait_for(self.app, |s| s["panel"]["digest"] == release.digest.as_str() && s["panel"]["turn"] == 0)
    }

    fn allow(&self, wanted: impl Fn(&str) -> bool) -> Result<()> {
        offered(&self.app.state()?).iter().filter(|label| wanted(label)).try_for_each(|label| click(self.app, label))
    }

    fn shot(&self, name: &str) -> Result<()> {
        self.app.shot(&self.out.join(name).with_extension("png"), None)?;
        Ok(())
    }
}

fn offered(state: &Value) -> Vec<String> {
    state::labels(state).into_iter().filter(|label| label.starts_with("Allow ")).map(Into::into).collect()
}

fn shows_typed(state: &Value) -> bool {
    state["panel"]["components"].to_string().contains(TYPED)
}
