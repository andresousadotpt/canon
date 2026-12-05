use std::path::Path;

use crate::catalog::{self, LoadError};
use crate::report::Report;

pub fn run(root: &Path) -> Result<Report, LoadError> {
    let catalog = catalog::load(root)?;
    Ok(Report::new(catalog.problems))
}
