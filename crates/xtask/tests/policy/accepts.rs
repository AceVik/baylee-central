use crate::fixture::{CONFIG, Fixture};

#[test]
fn a_clean_workspace_passes() {
    Fixture::new().accepts();
}

#[test]
fn the_workspace_must_forbid_unsafe() {
    let fixture = Fixture::new();
    let denies = "[workspace]
members = [\"crates/fixture\"]
resolver = \"3\"
[workspace.lints.rust]
unsafe_code = \"deny\"
";
    fixture.write("Cargo.toml", denies);
    fixture.rejects("Workspace unsafe prohibition is missing");
}

#[test]
fn aws_lc_is_built_from_its_own_sources() {
    const REFUSED: &str = "AWS-LC is not bound to its own sources: .cargo/config.toml needs AWS_LC_SYS_USE_SYSTEM = { value = \"0\", force = true } in [env]";
    let fixture = Fixture::new();
    for config in [
        "",
        "[env]\n",
        // commented out, the host's library, the host's variable first,
        // and the right line in a table Cargo does not read it from
        "[env]\n# AWS_LC_SYS_USE_SYSTEM = { value = \"0\", force = true }\n",
        "[env]\nAWS_LC_SYS_USE_SYSTEM = { value = \"1\", force = true }\n",
        "[env]\nAWS_LC_SYS_USE_SYSTEM = \"0\"\n",
        "[env]\n[alias]\nAWS_LC_SYS_USE_SYSTEM = { value = \"0\", force = true }\n",
    ] {
        fixture.write(".cargo/config.toml", config);
        fixture.rejects(REFUSED);
    }
    fixture.write(
        ".cargo/config.toml",
        &format!("[alias]\nx = \"run\"\n\n{CONFIG}"),
    );
    fixture.accepts();
}

#[test]
fn every_member_inherits_the_workspace_lints() {
    let fixture = Fixture::new();
    let manifest = crate::fixture::MANIFEST.replace("[lints]\nworkspace = true\n", "");
    fixture.write("crates/fixture/Cargo.toml", &manifest);
    fixture.rejects("Missing inherited lints: policy-fixture");
}
