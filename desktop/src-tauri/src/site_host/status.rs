//! カラムの状態のうち、WebView2 の値を UI に見せる形へ変える部分。

/// `COREWEBVIEW2_WEB_ERROR_STATUS` の値から、読み込みの失敗を表す名前を返す。
/// 失敗ではないとき（成功、利用者や snacchi が移動を取り消したとき）は `None`
pub fn load_failure(code: i32) -> Option<&'static str> {
    Some(match code {
        0 => "Unknown",
        1 => "CertificateCommonNameIsIncorrect",
        2 => "CertificateExpired",
        3 => "ClientCertificateContainsErrors",
        4 => "CertificateRevoked",
        5 => "CertificateIsInvalid",
        6 => "ServerUnreachable",
        7 => "Timeout",
        8 => "ErrorHttpInvalidServerResponse",
        9 => "ConnectionAborted",
        10 => "ConnectionReset",
        11 => "Disconnected",
        12 => "CannotConnect",
        13 => "HostNameNotResolved",
        // 別のページへ移ったときや、移動を取り消したとき
        14 => return None,
        15 => "RedirectFailed",
        16 => "UnexpectedError",
        17 => "ValidAuthenticationCredentialsRequired",
        18 => "ValidProxyAuthenticationRequired",
        _ => "Unknown",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;

    #[test]
    fn names_follow_the_webview2_enum() {
        let cases = [
            (COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN, Some("Unknown")),
            (COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT, Some("Timeout")),
            (
                COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT,
                Some("CannotConnect"),
            ),
            (
                COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED,
                Some("HostNameNotResolved"),
            ),
            (
                COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED,
                Some("Disconnected"),
            ),
            (COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED, None),
            (
                COREWEBVIEW2_WEB_ERROR_STATUS_REDIRECT_FAILED,
                Some("RedirectFailed"),
            ),
            (
                COREWEBVIEW2_WEB_ERROR_STATUS_UNEXPECTED_ERROR,
                Some("UnexpectedError"),
            ),
        ];
        for (status, name) in cases {
            assert_eq!(load_failure(status.0), name, "{}", status.0);
        }
    }

    #[test]
    fn unknown_codes_still_count_as_failures() {
        assert_eq!(load_failure(999), Some("Unknown"));
    }
}
