// Engine features added for the Rust editor. A custom engine re-exports this module from
// `exports/base.ts`, so games import everything from 'cc':
//   import { ScriptableObject, ISerializable, ISerializationCallbackReceiver } from 'cc';
export * from './ScriptableObject';
export * from './Serialization';
export * from './ComponentQuery';
export * from './SceneFormat';
export * from './InspectorAttributes';
export * from './EditorApi';
export * from './SerializableMap';
export * from './SerializationMetadata';
export * from './ManagedGraph';
export * from './ManagedNativeRuntime';
export type { ExternalReferenceKind, ExternalReferenceSchema, ExternalReferenceId, ExternalReferenceResolver, ExternalReferenceOptions } from './ExternalReference';

export * from './SerializableEvent';
export * from './CallableRegistry';
export * from './ManagedEventRuntime';
