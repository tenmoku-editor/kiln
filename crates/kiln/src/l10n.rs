// SPDX-License-Identifier: Apache-2.0

//! kiln's catalogue (kiln-l10n). Its command titles are keys derived from
//! their ids, `command-<id>`, which kiln-command's resolver reads.

/// A localized message or explicit verbatim text for Kiln controls.
pub use kiln_l10n::Text;

kiln_l10n::resources! {
    dynamic_prefixes = ["command-"];
    "en-US" => ["../l10n/en-US/kiln.ftl"],
}
