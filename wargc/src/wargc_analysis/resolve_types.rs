use crate::wargc_driver::Project;
use crate::wargc_errors::fatal::throw_fatal;

impl Project {
    pub fn resolve_types(&self) {
        for module in &self.modules {
            if let Some(ast) = &module.ast {

            } else {
                throw_fatal("an attempt to resolve types of an unready file")
            }
        }
    }
}