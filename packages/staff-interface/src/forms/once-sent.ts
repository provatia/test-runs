/**
 * What puts `next` in a field once the request that sent `sent` from it is
 * answered: what was entered there meanwhile stays.
 */
export function onceSent<Value>(
  sent: Value,
  next: Value,
): (held: Value) => Value {
  return (held) => (Object.is(held, sent) ? next : held);
}
