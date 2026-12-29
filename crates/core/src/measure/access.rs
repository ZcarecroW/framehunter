//! Who may record. Windows lets administrators and members of "Performance Log Users" do it. Joining that group once
//! saves the question at every recording and makes shader builds visible; it can be taken back.

use std::path::PathBuf;

use serde::Serialize;
use ts_rs::TS;
use windows::Win32::NetworkManagement::NetManagement::{
    LG_INCLUDE_INDIRECT, LOCALGROUP_USERS_INFO_0, MAX_PREFERRED_LENGTH, NetApiBufferFree,
    NetUserGetLocalGroups,
};
use windows::Win32::Security::Authentication::Identity::{GetUserNameExW, NameSamCompatible};
use windows::Win32::Security::{
    CheckTokenMembership, CreateWellKnownSid, LookupAccountSidW, PSID, SECURITY_MAX_SID_SIZE, SID_NAME_USE,
    WELL_KNOWN_SID_TYPE, WinBuiltinAdministratorsSid, WinBuiltinPerfLoggingUsersSid,
};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::core::{HSTRING, PCWSTR, PWSTR};

use crate::{Error, Result, elevate};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "RecordAccess.ts")]
pub enum RecordAccess {
    /// Windows asks at every recording, which then ends only with the game.
    Ask,
    /// Set up, but Windows notices it only after signing in again.
    AfterSignIn,
    Ready,
}

pub fn access() -> RecordAccess {
    if [WinBuiltinPerfLoggingUsersSid, WinBuiltinAdministratorsSid].into_iter().any(is_member) {
        RecordAccess::Ready
    } else if joined().unwrap_or(false) {
        RecordAccess::AfterSignIn
    } else {
        RecordAccess::Ask
    }
}

/// Puts this account into the group or takes it out again. Windows asks for administrator rights.
pub fn set(member: bool) -> Result<()> {
    let (group, user) = (group_name()?, user_name()?);
    let action = if member { "/add" } else { "/delete" };
    let net = system_folder()?.join("net.exe");
    let code = elevate::start(&net, &["localgroup", &group, &user, action])?.wait(60_000);
    if code == Some(0) { Ok(()) } else { Err(Error::Invalid(format!("net localgroup ended with {code:?}"))) }
}

struct Sid([u8; SECURITY_MAX_SID_SIZE as usize]);

impl Sid {
    fn new(group: WELL_KNOWN_SID_TYPE) -> Option<Self> {
        let mut sid = Self([0; SECURITY_MAX_SID_SIZE as usize]);
        let mut size = SECURITY_MAX_SID_SIZE;
        // SAFETY: the buffer has the size Windows names as the largest possible one.
        unsafe { CreateWellKnownSid(group, None, Some(sid.pointer()), &mut size) }.ok()?;
        Some(sid)
    }

    fn pointer(&mut self) -> PSID {
        PSID(self.0.as_mut_ptr().cast())
    }
}

fn is_member(group: WELL_KNOWN_SID_TYPE) -> bool {
    let mut member = false.into();
    let Some(mut sid) = Sid::new(group) else { return false };
    // SAFETY: a valid group id and a plain out-parameter.
    unsafe { CheckTokenMembership(None, sid.pointer(), &mut member) }.is_ok() && member.as_bool()
}

/// The group has another name in every language of Windows.
fn group_name() -> Result<String> {
    let unknown = || Error::Invalid("the group for performance logs is unknown".into());
    let mut sid = Sid::new(WinBuiltinPerfLoggingUsersSid).ok_or_else(unknown)?;
    let (mut name, mut domain) = ([0u16; 256], [0u16; 256]);
    let (mut name_size, mut domain_size) = (256, 256);
    let mut kind = SID_NAME_USE::default();
    // SAFETY: both buffers have the sizes that are passed.
    unsafe {
        LookupAccountSidW(
            PCWSTR::null(),
            sid.pointer(),
            Some(PWSTR(name.as_mut_ptr())),
            &mut name_size,
            Some(PWSTR(domain.as_mut_ptr())),
            &mut domain_size,
            &mut kind,
        )
    }
    .map_err(|_| unknown())?;
    Ok(String::from_utf16_lossy(&name[..name_size as usize]))
}

/// `PC\name`
fn user_name() -> Result<String> {
    let mut name = [0u16; 512];
    let mut size = 512;
    // SAFETY: the buffer has the size that is passed.
    if unsafe { GetUserNameExW(NameSamCompatible, Some(PWSTR(name.as_mut_ptr())), &mut size) } {
        Ok(String::from_utf16_lossy(&name[..size as usize]))
    } else {
        Err(Error::Invalid("the name of this account is unknown".into()))
    }
}

/// Whether the account belongs to the group, even if this session does not know it yet.
fn joined() -> Result<bool> {
    let (group, user) = (group_name()?, HSTRING::from(user_name()?));
    let mut list = std::ptr::null_mut();
    let (mut count, mut total) = (0, 0);
    // SAFETY: Windows allocates the list; it is read within its length and freed once.
    unsafe {
        let status = NetUserGetLocalGroups(
            None,
            &user,
            0,
            LG_INCLUDE_INDIRECT,
            &mut list,
            MAX_PREFERRED_LENGTH,
            &mut count,
            &mut total,
        );
        if status != 0 || list.is_null() {
            return Ok(false);
        }
        let groups = std::slice::from_raw_parts(list.cast::<LOCALGROUP_USERS_INFO_0>(), count as usize);
        let found = groups.iter().any(|g| g.lgrui0_name.to_string().is_ok_and(|name| name == group));
        NetApiBufferFree(Some(list.cast()));
        Ok(found)
    }
}

fn system_folder() -> Result<PathBuf> {
    let mut path = [0u16; 260];
    // SAFETY: the length of the slice is passed along.
    let length = unsafe { GetSystemDirectoryW(Some(&mut path)) } as usize;
    match path.get(..length).filter(|p| !p.is_empty()) {
        Some(path) => Ok(String::from_utf16_lossy(path).into()),
        None => Err(Error::Invalid("the folder of Windows is unknown".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads only: joining and leaving would change this PC.
    #[test]
    fn knows_the_group_and_the_account() {
        assert!(!group_name().unwrap().is_empty());
        assert!(user_name().unwrap().contains('\\'));
        assert!(system_folder().unwrap().join("net.exe").is_file());
        joined().unwrap();
        access();
    }

    #[test]
    fn options_cannot_break_out_of_their_quotes() {
        let net = system_folder().unwrap().join("net.exe");
        for bad in ["a\" /delete \"b", "C:\\x\\"] {
            assert!(matches!(elevate::start(&net, &[bad]), Err(Error::Invalid(_))));
        }
        assert!(elevate::start(std::path::Path::new("net.exe"), &[]).is_err());
    }
}
