//! `magvault usb …` on a client: field backup set status, Prepare, Clean and Open (PLAN.md "USB
//! drive diagnostics and prepare").

use super::args::{scan_roots, Cli};
use crate::config;
use crate::error::{Error, Result};
use crate::fieldset::usb;

/// `magvault usb [status|prepare|prepare-master|prepare-slave|clean|open]`.
pub(super) fn command(cc: &config::ClientConfig, cli: &mut Cli) -> Result<()> {
    let roots = scan_roots(cli);
    let sub = cli.positional.first().cloned().unwrap_or_else(|| "status".into());
    let yes = cli.flag(&["--yes", "-y"]);
    match sub.as_str() {
        "status" => {
            cli.reject_unknown(&[])?;
            usb::status(cc, &roots)?;
        }
        "prepare" => {
            cli.reject_unknown(&[])?;
            usb::prepare_interactive(cc, &roots)?;
        }
        "prepare-master" => {
            let device = cli.take("--device").ok_or_else(|| Error::new("prepare-master needs --device".into()))?;
            let label = cli.take("--label").ok_or_else(|| Error::new("prepare-master needs --label".into()))?;
            cli.reject_unknown(&["--yes", "-y"])?;
            usb::prepare_master_cmd(cc, &device, &label, yes)?;
        }
        "prepare-slave" => {
            let device = cli.take("--device").ok_or_else(|| Error::new("prepare-slave needs --device".into()))?;
            let set = cli.take("--set");
            cli.reject_unknown(&["--yes", "-y"])?;
            usb::prepare_slave_cmd(cc, &device, set.as_deref(), yes, &roots)?;
        }
        "clean" => {
            let set = cli.take("--set");
            cli.reject_unknown(&["--yes", "-y"])?;
            usb::clean(cc, set.as_deref(), yes, &roots, crate::fieldset::Sudo::Prompt)?;
        }
        "open" => {
            let set = cli.take("--set");
            cli.reject_unknown(&[])?;
            usb::open(cc, set.as_deref(), &roots, crate::fieldset::Sudo::Prompt)?;
        }
        other => bail!("unknown usb command {other:?} (status, prepare, prepare-master, prepare-slave, clean, open)"),
    }
    Ok(())
}
