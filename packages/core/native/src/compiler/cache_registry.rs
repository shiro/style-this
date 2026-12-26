use super::dependency_tracker::DependencyTracker;
use futures::lock::Mutex as FutureMutex;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// Evaluated identifiers of a file, locked while the file is being evaluated
type FileValueCache = Rc<FutureMutex<HashSet<String>>>;

/// The Rust-side caches used during CSS transformation, the evaluated CSS is stored in the caches of
/// the `cacheRegistry` option.
#[derive(Clone, Default)]
pub struct CacheRegistry {
    /// Value cache - stores evaluated identifiers per file
    pub(crate) value_cache: Rc<RefCell<HashMap<String, FileValueCache>>>,
    /// Atomic CSS class cache - Maps CSS declaration to atomic class name
    /// e.g., "margin-top:10px" -> "a1b2c"
    atomic_css_cache: Rc<RefCell<HashMap<String, String>>>,
    /// Atomized declarations of each file's latest evaluation
    file_atomic_declarations: Rc<RefCell<HashMap<String, BTreeSet<String>>>>,
    /// Dependency tracker for variable imports
    dependency_tracker: Rc<RefCell<DependencyTracker>>,
    /// Source of files loaded as dependencies, as of their cached values
    module_code: Rc<RefCell<HashMap<String, String>>>,
}

impl CacheRegistry {
    /// Get or create the value cache for a specific file
    pub fn get_or_create_value_cache(&self, filepath: String) -> FileValueCache {
        let mut cache = self.value_cache.borrow_mut();
        cache
            .entry(filepath)
            .or_insert_with(|| Rc::new(FutureMutex::new(HashSet::new())))
            .clone()
    }

    /// Insert an atomic CSS class into the cache
    pub fn insert_atomic_class(&self, declaration: String, class_name: String) {
        self.atomic_css_cache
            .borrow_mut()
            .insert(declaration, class_name);
    }

    /// Get all atomic CSS rules as a string
    pub fn get_all_atomic_css(&self) -> String {
        let cache = self.atomic_css_cache.borrow();
        let mut entries: Vec<(&String, &String)> = cache.iter().collect();
        super::atomic::sort_atomic_rules(&mut entries);

        entries
            .into_iter()
            .map(|(declaration, class_name)| format!(".{} {{ {} }}", class_name, declaration))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn set_file_atomic_declarations(&self, filepath: &str, declarations: BTreeSet<String>) {
        self.file_atomic_declarations
            .borrow_mut()
            .insert(filepath.to_string(), declarations);
    }

    /// Atomic CSS of the declarations of a file, see `rank_layered_atomic_css`
    pub fn get_file_atomic_css(&self, filepath: &str) -> String {
        match self.file_atomic_declarations.borrow().get(filepath) {
            Some(declarations) => super::atomic::rank_layered_atomic_css(declarations),
            None => String::new(),
        }
    }

    /// Clear value cache for a specific file
    pub fn clear_file(&self, filepath: &str) {
        self.value_cache.borrow_mut().remove(filepath);
    }

    /// Clear the given cached values of a file, `None` clears all of them
    pub fn clear_values(&self, filepath: &str, names: Option<&HashSet<String>>) {
        let Some(names) = names else {
            self.clear_file(filepath);
            return;
        };
        let cleared = match self.value_cache.borrow().get(filepath) {
            Some(values) => match Self::lock_idle(values) {
                Some(mut values) => {
                    values.retain(|name| !names.contains(name));
                    true
                }
                None => false,
            },
            None => true,
        };
        // a running evaluation keeps its own (now detached) entry
        if !cleared {
            self.clear_file(filepath);
        }
    }

    /// Get the names of all cached values of a file, `None` while they're being evaluated
    pub fn cached_values(&self, filepath: &str) -> Option<HashSet<String>> {
        match self.value_cache.borrow().get(filepath) {
            Some(values) => Some(Self::lock_idle(values)?.clone()),
            None => Some(HashSet::new()),
        }
    }

    /// Locks a file's values unless an evaluation of it is running. Evaluations hold a reference to
    /// the entry until they're done, they release the lock while awaiting their dependencies.
    fn lock_idle(
        values: &FileValueCache,
    ) -> Option<futures::lock::MutexGuard<'_, HashSet<String>>> {
        if Rc::strong_count(values) > 1 {
            return None;
        }
        values.try_lock()
    }

    /// Store the source of a file loaded as a dependency, unless there already is one
    ///
    /// Cached values are only re-evaluated once invalidated, the first loaded source is the one
    /// they were evaluated from.
    pub fn record_module_code(&self, filepath: &str, code: &str) {
        self.module_code
            .borrow_mut()
            .entry(filepath.to_string())
            .or_insert_with(|| code.to_string());
    }

    pub fn module_code(&self, filepath: &str) -> Option<String> {
        self.module_code.borrow().get(filepath).cloned()
    }

    pub fn has_module_code(&self, filepath: &str) -> bool {
        self.module_code.borrow().contains_key(filepath)
    }

    /// Update the stored source of a file after it changed (`None` if deleted), returns the
    /// previous one
    pub fn update_module_code(&self, filepath: &str, code: Option<String>) -> Option<String> {
        let mut module_code = self.module_code.borrow_mut();
        let previous = module_code.get_mut(filepath)?;
        match code {
            Some(code) => Some(std::mem::replace(previous, code)),
            None => module_code.remove(filepath),
        }
    }

    /// Drop the registrations of `filepath` on files it no longer imports, see
    /// `DependencyTracker::retain_file_imports`
    pub fn retain_file_imports(&self, filepath: &str, module_ids: &HashSet<String>) {
        let unimported = self
            .dependency_tracker
            .borrow()
            .retain_file_imports(filepath, module_ids);
        // changes of files nothing imports aren't checked, their values would become outdated
        for file in unimported {
            self.clear_file(&file);
            self.update_module_code(&file, None);
        }
    }

    /// Get reference to dependency tracker
    pub fn dependency_tracker(&self) -> Rc<RefCell<DependencyTracker>> {
        self.dependency_tracker.clone()
    }
}
