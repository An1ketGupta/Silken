//! Brightness of the built-in screen, through WMI. Used only on the status thread.
//! External monitors don't have it, so on most desktop PCs there is nothing here.
use shell_core::panel::nearest;
use windows::Win32::System::{Com::*, Ole::{SafeArrayGetElement, SafeArrayGetUBound}, Rpc::*, Variant::*, Wmi::*};
use windows::core::*;

#[implement(IWbemObjectSink)]
struct OnChange(Box<dyn Fn(u8)>);
impl IWbemObjectSink_Impl for OnChange_Impl {
    fn Indicate(&self, n: i32, all: *const Option<IWbemClassObject>) -> Result<()> {
        // Windows hands over an array of `n` objects that stays valid during this call.
        for o in unsafe { std::slice::from_raw_parts(all, n.max(0) as usize) }.iter().flatten() { if let Some(p) = percent(o, w!("Brightness")) { (self.0)(p) } }
        Ok(())
    }
    fn SetStatus(&self, _: i32, _: HRESULT, _: &BSTR, _: Ref<IWbemClassObject>) -> Result<()> { Ok(()) }
}

pub(crate) struct Screen { wmi: IWbemServices, sink: IWbemObjectSink, levels: Vec<u8> }

fn get(o: &IWbemClassObject, name: PCWSTR) -> Result<VARIANT> {
    let mut v = VARIANT::default();
    unsafe { o.Get(name, 0, &mut v, None, None)? }
    Ok(v)
}
fn percent(o: &IWbemClassObject, name: PCWSTR) -> Option<u8> { i32::try_from(&get(o, name).ok()?).ok().map(|p| p.clamp(0, 100) as u8) }

/// The brightness steps the screen has. Empty if it doesn't say.
fn levels(o: &IWbemClassObject) -> Vec<u8> {
    let Ok(v) = get(o, w!("Level")) else { return vec![] };
    if v.vt() != VARENUM(VT_ARRAY.0 | VT_UI1.0) { return vec![] }
    unsafe {
        let a = v.Anonymous.Anonymous.Anonymous.parray;
        let last = SafeArrayGetUBound(a, 1).unwrap_or(-1);
        (0..=last).filter_map(|i| { let mut b = 0u8; SafeArrayGetElement(a, &i, &mut b as *mut _ as _).ok().map(|_| b) }).collect()
    }
}

fn first(wmi: &IWbemServices, query: &str) -> Option<IWbemClassObject> {
    unsafe {
        let all = wmi.ExecQuery(&"WQL".into(), &query.into(), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None).ok()?;
        let (mut one, mut n) = ([None], 0);
        // The limit keeps a stuck WMI service from stopping the other status items.
        let _ = all.Next(3000, &mut one, &mut n);
        one[0].take()
    }
}

impl Screen {
    /// `changed` gets the new brightness whenever it changes, whoever changed it. None without a built-in screen.
    pub fn new(changed: impl Fn(u8) + 'static) -> Option<Self> {
        unsafe {
            let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
            let none = BSTR::new();
            let wmi = locator.ConnectServer(&"ROOT\\WMI".into(), &none, &none, &none, WBEM_FLAG_CONNECT_USE_MAX_WAIT.0, &none, None).ok()?;
            CoSetProxyBlanket(&wmi, RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE).ok()?;
            let levels = levels(&first(&wmi, "SELECT * FROM WmiMonitorBrightness WHERE Active = TRUE")?);
            let sink: IWbemObjectSink = OnChange(Box::new(changed)).into();
            wmi.ExecNotificationQueryAsync(&"WQL".into(), &"SELECT * FROM WmiMonitorBrightnessEvent".into(), WBEM_GENERIC_FLAG_TYPE(0), None, &sink).ok()?;
            Some(Self { wmi, sink, levels })
        }
    }
    /// Asks the screen. Takes a while, so use what `changed` reports where possible.
    pub fn read(&self) -> Option<u8> { percent(&first(&self.wmi, "SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active = TRUE")?, w!("CurrentBrightness")) }

    /// Returns the step that was asked for. Windows can lose a change made right after another
    /// one and still report success, so read it back once things are quiet.
    pub fn set(&self, to: u8) -> Result<u8> {
        let to = nearest(&self.levels, to);
        unsafe {
            let missing = || Error::from_hresult(HRESULT(-1));
            let screen = first(&self.wmi, "SELECT * FROM WmiMonitorBrightnessMethods WHERE Active = TRUE").ok_or_else(missing)?;
            let path = BSTR::try_from(&get(&screen, w!("__PATH"))?)?;
            let mut class = None;
            self.wmi.GetObject(&"WmiMonitorBrightnessMethods".into(), WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut class), None)?;
            let (mut takes, mut gives) = (None, None);
            class.ok_or_else(missing)?.GetMethod(w!("WmiSetBrightness"), 0, &mut takes, &mut gives)?;
            let input = takes.ok_or_else(missing)?.SpawnInstance(0)?;
            input.Put(w!("Timeout"), 0, &VARIANT::from(1i32), 0)?;
            input.Put(w!("Brightness"), 0, &VARIANT::from(to), 0)?;
            self.wmi.ExecMethod(&path, &"WmiSetBrightness".into(), WBEM_GENERIC_FLAG_TYPE(0), None, &input, None, None)?;
            Ok(to)
        }
    }
}
impl Drop for Screen { fn drop(&mut self) { unsafe { let _ = self.wmi.CancelAsyncCall(&self.sink); } } }
