//! The validated, immutable application model.

use crate::resource::Resource;

#[derive(Debug)]
pub struct StudioModel {
    resources: Vec<Resource>,
    order: Vec<usize>,
}

impl StudioModel {
    pub(crate) fn new(resources: Vec<Resource>, order: Vec<usize>) -> Self {
        Self { resources, order }
    }

    pub fn resources(&self) -> &[Resource] {
        &self.resources
    }

    /// Resources ordered so that dependencies come before dependents.
    pub fn start_order(&self) -> Vec<&Resource> {
        self.order.iter().map(|&i| &self.resources[i]).collect()
    }
}
