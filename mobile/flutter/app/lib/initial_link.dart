/// Turns the route Flutter hands over at launch into a `todos://` link for the core parser. A path route gets the scheme
/// back; anything else is passed through, and the parser rejects what it does not allow.
String linkFromInitialRoute(String route) =>
    route.startsWith('/') ? 'todos:/$route' : route;
