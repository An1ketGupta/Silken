// The shop sends buyers back here with their key in the address. Show it, then take it out of the address,
// so it isn't left in the browser's history. Nothing is sent anywhere.
const at = new URLSearchParams(location.search), $ = id => document.getElementById(id);
if (location.search) history.replaceState(null, '', location.pathname);
const status = at.get('status'), key = at.get('license_key') || '';
if (status && status !== 'succeeded') {
  const waiting = status === 'processing';
  $('title').textContent = waiting ? 'Your payment is being checked' : 'The payment didn’t go through';
  $('lead').textContent = waiting ? 'Your licence key arrives by email as soon as it is done.' : 'The shop didn’t complete it, so there is no key. You can try again from the Buy page.';
  if (!waiting) $('steps').hidden = $('late').hidden = true;
} else if (/^[\w-]{6,80}$/.test(key)) { // Never show anything else that an address could carry
  $('lead').textContent = 'This is your licence key. It is on its way to you by email too.';
  $('code').textContent = key;
  $('key').hidden = false;
  $('copy').onclick = () => navigator.clipboard.writeText(key).then(() => { $('copied').textContent = 'Copied'; }, () => { $('copied').textContent = 'Select the key and press Ctrl+C'; });
}
