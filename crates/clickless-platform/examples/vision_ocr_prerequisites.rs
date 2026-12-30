//! Explicit developer probe for supported offline Windows OCR prerequisites.
//! Not part of the product binary: never shows a picker, grants permission,
//! acquires a frame, runs recognition, downloads or retains any user data.
use std::process::ExitCode;

const FLAG: &str = "--check-offline-prerequisites";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
enum Identity {
    Packaged,
    Unpackaged,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    ExplicitFlagRequired,
    WrongPlatform,
    Unpackaged,
    IdentityUnverified,
    WinRtUnavailable,
    NoLocalRecognizer,
    InvalidRecognizerLimit,
    CaptureApiUnavailable,
    PrerequisitesPresentNotAuthorized,
}

impl Status {
    fn message(self) -> &'static str {
        match self {
            Self::ExplicitFlagRequired => {
                "Explicit probe flag required: --check-offline-prerequisites"
            }
            Self::WrongPlatform => "Not run: Windows is required",
            Self::Unpackaged => "Unavailable: the process does not have Windows package identity",
            Self::IdentityUnverified => {
                "Unavailable: Windows package identity could not be verified"
            }
            Self::WinRtUnavailable => "Unavailable: Windows OCR/WinRT capability query failed",
            Self::NoLocalRecognizer => "Unavailable: no supported OCR language is installed",
            Self::InvalidRecognizerLimit => "Unavailable: OCR engine returned no valid image limit",
            Self::CaptureApiUnavailable => {
                "Unavailable: Windows Graphics Capture API is not supported here"
            }
            Self::PrerequisitesPresentNotAuthorized => {
                "Prerequisites present only; no permission, frame capture, OCR, or native preview checked"
            }
        }
    }
}

trait Probe {
    fn package_identity(&self) -> Identity;
    fn query_already_installed_capabilities(&self) -> Option<Capabilities>;
}

#[derive(Clone, Copy)]
struct Capabilities {
    local_languages: u32,
    max_image_dimension: u32,
    capture_api_supported: bool,
}

fn inspect(explicit: bool, windows: bool, probe: &impl Probe) -> Status {
    // Do not touch the platform or activate the package APIs on an ordinary run.
    if !explicit {
        return Status::ExplicitFlagRequired;
    }
    if !windows {
        return Status::WrongPlatform;
    }
    match probe.package_identity() {
        Identity::Unpackaged => return Status::Unpackaged,
        Identity::Unknown => return Status::IdentityUnverified,
        Identity::Packaged => {}
    }
    let Some(info) = probe.query_already_installed_capabilities() else {
        return Status::WinRtUnavailable;
    };
    if info.local_languages == 0 {
        return Status::NoLocalRecognizer;
    }
    if info.max_image_dimension == 0 {
        return Status::InvalidRecognizerLimit;
    }
    if !info.capture_api_supported {
        return Status::CaptureApiUnavailable;
    }
    Status::PrerequisitesPresentNotAuthorized
}

struct Native;

#[cfg(windows)]
impl Probe for Native {
    fn package_identity(&self) -> Identity {
        use windows_sys::Win32::Foundation::{
            APPMODEL_ERROR_NO_PACKAGE, ERROR_INSUFFICIENT_BUFFER,
        };
        use windows_sys::Win32::Storage::Packaging::Appx::{
            GetCurrentPackageFullName, PACKAGE_FULL_NAME_MAX_LENGTH,
        };

        let mut count = 0u32;
        // The documented null-buffer query suffices to prove package
        // identity. No allocation, retrieval or display of the package name.
        let result = unsafe { GetCurrentPackageFullName(&mut count, std::ptr::null_mut()) };
        match result {
            APPMODEL_ERROR_NO_PACKAGE => Identity::Unpackaged,
            ERROR_INSUFFICIENT_BUFFER
                if (2..=PACKAGE_FULL_NAME_MAX_LENGTH + 1).contains(&count) =>
            {
                Identity::Packaged
            }
            _ => Identity::Unknown,
        }
    }

    fn query_already_installed_capabilities(&self) -> Option<Capabilities> {
        use windows::Graphics::Capture::GraphicsCaptureSession;
        use windows::Media::Ocr::OcrEngine;
        use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

        struct Apartment;
        impl Drop for Apartment {
            fn drop(&mut self) {
                // Only constructed after S_OK/S_FALSE, on this same thread.
                unsafe { RoUninitialize() };
            }
        }

        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.ok()?;
        let _apartment = Apartment;

        // Counts only; do not enumerate or print locally installed languages.
        // Checking the surface API is not a picker, access request or session.
        let local_languages = OcrEngine::AvailableRecognizerLanguages()
            .ok()?
            .Size()
            .ok()?;
        let max_image_dimension = OcrEngine::MaxImageDimension().ok()?;
        let capture_api_supported = GraphicsCaptureSession::IsSupported().ok()?;
        Some(Capabilities {
            local_languages,
            max_image_dimension,
            capture_api_supported,
        })
    }
}

#[cfg(not(windows))]
impl Probe for Native {
    fn package_identity(&self) -> Identity {
        // Never reached: inspect rejects non-Windows before probing anything.
        Identity::Unknown
    }

    fn query_already_installed_capabilities(&self) -> Option<Capabilities> {
        None
    }
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let explicit = args.next().is_some_and(|flag| flag == FLAG) && args.next().is_none();
    let status = inspect(explicit, cfg!(windows), &Native);
    println!("{}", status.message());
    if status == Status::PrerequisitesPresentNotAuthorized {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Fake {
        identity: Identity,
        capabilities: Option<Capabilities>,
        identity_calls: Cell<u8>,
        capability_calls: Cell<u8>,
    }

    impl Probe for Fake {
        fn package_identity(&self) -> Identity {
            self.identity_calls.set(self.identity_calls.get() + 1);
            self.identity
        }

        fn query_already_installed_capabilities(&self) -> Option<Capabilities> {
            self.capability_calls.set(self.capability_calls.get() + 1);
            self.capabilities
        }
    }

    impl Fake {
        fn check(&self, explicit: bool, windows: bool, status: Status, calls: (u8, u8)) {
            self.identity_calls.set(0);
            self.capability_calls.set(0);
            assert_eq!(inspect(explicit, windows, self), status);
            assert_eq!(
                (self.identity_calls.get(), self.capability_calls.get()),
                calls
            );
        }
    }

    const READY: Capabilities = Capabilities {
        local_languages: 1,
        max_image_dimension: 2048,
        capture_api_supported: true,
    };

    #[test]
    fn flag_and_platform_gate_before_any_queries() {
        let fake = Fake {
            identity: Identity::Packaged,
            capabilities: Some(READY),
            identity_calls: Cell::default(),
            capability_calls: Cell::default(),
        };
        fake.check(false, true, Status::ExplicitFlagRequired, (0, 0));
        fake.check(true, false, Status::WrongPlatform, (0, 0));
    }

    #[test]
    fn standalone_or_unknown_package_cannot_invoke_winrt() {
        for (identity, status) in [
            (Identity::Unpackaged, Status::Unpackaged),
            (Identity::Unknown, Status::IdentityUnverified),
        ] {
            Fake {
                identity,
                capabilities: Some(READY),
                identity_calls: Cell::default(),
                capability_calls: Cell::default(),
            }
            .check(true, true, status, (1, 0));
        }
    }

    #[test]
    fn only_current_installed_capabilities_can_check_out_but_never_grant_authority() {
        for (capabilities, status) in [
            (None, Status::WinRtUnavailable),
            (
                Some(Capabilities {
                    local_languages: 0,
                    ..READY
                }),
                Status::NoLocalRecognizer,
            ),
            (
                Some(Capabilities {
                    max_image_dimension: 0,
                    ..READY
                }),
                Status::InvalidRecognizerLimit,
            ),
            (
                Some(Capabilities {
                    capture_api_supported: false,
                    ..READY
                }),
                Status::CaptureApiUnavailable,
            ),
            (Some(READY), Status::PrerequisitesPresentNotAuthorized),
        ] {
            Fake {
                identity: Identity::Packaged,
                capabilities,
                identity_calls: Cell::default(),
                capability_calls: Cell::default(),
            }
            .check(true, true, status, (1, 1));
        }
    }
}
