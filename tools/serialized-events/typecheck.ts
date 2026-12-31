import { SerializableEvent, type SerializableEventSubscription } from './SerializableEvent';
const empty = new SerializableEvent();
empty.invoke();
const typed = new SerializableEvent<[count: number, label: string, enabled: boolean, tail: object]>();
const subscription: SerializableEventSubscription = typed.subscribe((n, label, enabled, tail) => {
    n.toFixed(); label.toUpperCase(); enabled.valueOf(); Object.keys(tail);
});
typed.invoke(1, 'valid', true, {});
subscription.dispose();
new SerializableEvent<readonly [number]>().invoke(2);
// @ts-expect-error event tuple is missing an argument
typed.invoke(1, 'wrong', false);
// @ts-expect-error incorrect number type, no coercion
typed.invoke('wrong', 'label', true, {});
// @ts-expect-error wrong callback parameter type
typed.subscribe((n: string) => n.toUpperCase());
// @ts-expect-error event arity is bounded
new SerializableEvent<[number, number, number, number, number]>();
// @ts-expect-error no unbounded array arity
new SerializableEvent<number[]>();
// @ts-expect-error empty event has no arguments
empty.invoke(1);
