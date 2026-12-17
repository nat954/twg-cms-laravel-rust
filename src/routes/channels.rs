use laravel::broadcast::Channels;

/// Content changes go out on the public `cms` channel, which needs no authorization.
pub fn routes(_channel: &mut Channels) {}
