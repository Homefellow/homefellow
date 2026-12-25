use homefellow_ffi::{Header, Response, Transport, TransportError};

/// The phone's transport, played by a plain HTTP client: an https:// address is sent as http:// to the test
/// mailbox, so the request mapping is exercised end to end.
pub struct PlainTransport;

impl Transport for PlainTransport {
    fn post(
        &self,
        url: String,
        headers: Vec<Header>,
        body: Vec<u8>,
    ) -> Result<Response, TransportError> {
        let url = url.replacen("https://", "http://", 1);
        let agent = ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .http_status_as_error(false)
                .build(),
        );
        let mut call = agent.post(&url);
        for h in headers {
            call = call.header(h.name, h.value);
        }
        let response = call.send(&body[..]).map_err(|e| TransportError::NoAnswer {
            reason: e.to_string(),
        })?;
        let status = response.status().as_u16();
        let body = response
            .into_body()
            .read_to_vec()
            .map_err(|e| TransportError::NoAnswer {
                reason: e.to_string(),
            })?;
        Ok(Response { status, body })
    }
}
