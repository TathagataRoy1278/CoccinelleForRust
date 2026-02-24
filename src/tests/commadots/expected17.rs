fn main() {
    let mut lock = get_mut_pool!(dbus_context.engine; pool_uuid; default_return; return_message);
}
