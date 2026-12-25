//! What is said when a search service cannot be asked, or does not answer as it should.

pub const NEED_NAME: &str = "Give it a name.";
pub const BAD_ADDRESS: &str = "This is not a full address, such as https://example.com/search";
pub const NEED_HTTPS: &str =
    "The address must begin with https. Only a server in your own network may use http.";
pub const NEED_QUERY: &str = "Write {query} where the search words belong.";
pub const NEED_KEY_PLACE: &str = "Write {key} in the address where the key belongs.";
pub const BAD_HEADER: &str = "The name of the header is not right. An example is X-API-Key";
pub const BAD_BODY: &str =
    "The body is not valid JSON. Put the search words in quotes, like \"{query}\".";
pub const BAD_KEY: &str = "The key has characters that cannot be sent.";
pub const NEED_KEY: &str = "Enter the key first.";

pub const NO_ANSWER: &str = "It could not be reached. Check the address and the connection.";
pub const SLOW: &str = "It did not answer in time.";
pub const MOVED: &str =
    "It sends on to another address, and the key does not go there. Use the new address.";
pub const TOO_LARGE: &str = "Its answer is too large.";
pub const NOT_JSON: &str = "It answered, but not with JSON.";
pub const EMPTY: &str = "It answered, but found nothing.";
pub const NO_LIST: &str = "It answered, but no list of results was found.";
pub const HOLDS: &str = "The answer holds:";
pub const REFUSED_KEY: &str = "It does not accept this key.";
pub const REFUSED: &str =
    "It does not allow this. It may need a key; SearXNG must allow the json format in its settings.";
pub const LIMIT: &str = "Its limit is reached. It rests for a while.";
pub const NOT_THERE: &str = "Nothing is at this address (404).";
pub const NOT_TAKEN: &str = "It did not accept the search";
pub const BROKEN: &str = "It has a problem of its own. Try again later.";
