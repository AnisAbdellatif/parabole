use super::AppCore;

fn assert_send<T: Send>() {}

#[test]
fn app_core_is_send() {
    assert_send::<AppCore>();
}
