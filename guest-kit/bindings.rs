// Compile the bindings in the component's own crate. The WIT path is relative
// to that crate's manifest. No path-dependent Cargo package IDs enter the build.
macro_rules! sandbox {
    ($app:ident, $wit:literal) => {
        wit_bindgen::generate!({ path: $wit, world: "sandbox" });
        use exports::tn::host_trial::application::*;
        export!($app);
    };
}
