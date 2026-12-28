use browser::TabHandle;
use cdp_protocol::security as cdp;

use crate::core::dispatch::{DispatchError, Outcome, reply};

pub(super) async fn execute(command: cdp::Command, tab: &TabHandle) -> Outcome {
    match command {
        // https://chromedevtools.github.io/devtools-protocol/tot/Security/#method-setIgnoreCertificateErrors
        cdp::Command::SetIgnoreCertificateErrors(params) => {
            tab.set_ignore_certificate_errors(params.ignore)
                .await
                .map_err(|error| DispatchError::Failed(error.to_string()))?;
            reply::<cdp::SetIgnoreCertificateErrorsParams>(cdp::SetIgnoreCertificateErrorsResult {})
        }
    }
}
