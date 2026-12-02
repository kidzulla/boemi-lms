//! Prints the OpenAPI document as YAML (`docs/TRD.md` 12.1):
//! `cargo run --bin export-openapi > contracts/openapi.yaml`.

use boemi_api::ApiDoc;
use utoipa::OpenApi;

fn main() -> anyhow::Result<()> {
    let yaml = ApiDoc::openapi().to_yaml()?;
    print!("{yaml}");
    Ok(())
}
