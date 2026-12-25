//! Secrets encrypted with an AES-GCM key that never leaves the Android Keystore.
//! Only ciphertext (IV followed by data) is written to app-private storage.

use std::path::PathBuf;

use jni::objects::{JByteArray, JObject, JValue};
use jni::JNIEnv;

use super::bridge::{fail, files_dir, with_context};
use crate::platform::traits::PlatformError;

const KEYSTORE: &str = "AndroidKeyStore";
const KEY_ALIAS: &str = "aureo_secrets_v1";
const TRANSFORM: &str = "AES/GCM/NoPadding";
const SECRETS_DIR: &str = "secrets";
const PURPOSE_ENCRYPT_DECRYPT: i32 = 3;
const MODE_ENCRYPT: i32 = 1;
const MODE_DECRYPT: i32 = 2;
const KEY_BITS: i32 = 256;
const GCM_TAG_BITS: i32 = 128;

fn secret_path(name: &str) -> Result<PathBuf, PlatformError> {
    let dir = files_dir()?.join(SECRETS_DIR);
    std::fs::create_dir_all(&dir).map_err(fail)?;
    Ok(dir.join(format!("{name}.bin")))
}

fn string<'a>(env: &mut JNIEnv<'a>, s: &str) -> Result<JObject<'a>, PlatformError> {
    Ok(env.new_string(s).map_err(fail)?.into())
}

fn load_keystore<'a>(env: &mut JNIEnv<'a>) -> Result<JObject<'a>, PlatformError> {
    let kind = string(env, KEYSTORE)?;
    let ks = env
        .call_static_method(
            "java/security/KeyStore",
            "getInstance",
            "(Ljava/lang/String;)Ljava/security/KeyStore;",
            &[JValue::Object(&kind)],
        )
        .and_then(|v| v.l())
        .map_err(fail)?;
    env.call_method(
        &ks,
        "load",
        "(Ljava/security/KeyStore$LoadStoreParameter;)V",
        &[JValue::Object(&JObject::null())],
    )
    .map_err(fail)?;
    Ok(ks)
}

fn create_key(env: &mut JNIEnv<'_>) -> Result<(), PlatformError> {
    let alias = string(env, KEY_ALIAS)?;
    let builder = env
        .new_object(
            "android/security/keystore/KeyGenParameterSpec$Builder",
            "(Ljava/lang/String;I)V",
            &[JValue::Object(&alias), JValue::Int(PURPOSE_ENCRYPT_DECRYPT)],
        )
        .map_err(fail)?;
    let string_class = env.find_class("java/lang/String").map_err(fail)?;
    for (method, value) in [
        ("setBlockModes", "GCM"),
        ("setEncryptionPaddings", "NoPadding"),
    ] {
        let item = string(env, value)?;
        let arr = env.new_object_array(1, &string_class, item).map_err(fail)?;
        env.call_method(
            &builder,
            method,
            "([Ljava/lang/String;)Landroid/security/keystore/KeyGenParameterSpec$Builder;",
            &[JValue::Object(&arr)],
        )
        .map_err(fail)?;
    }
    env.call_method(
        &builder,
        "setKeySize",
        "(I)Landroid/security/keystore/KeyGenParameterSpec$Builder;",
        &[JValue::Int(KEY_BITS)],
    )
    .map_err(fail)?;
    let spec = env
        .call_method(
            &builder,
            "build",
            "()Landroid/security/keystore/KeyGenParameterSpec;",
            &[],
        )
        .and_then(|v| v.l())
        .map_err(fail)?;
    let (alg, provider) = (string(env, "AES")?, string(env, KEYSTORE)?);
    let generator = env
        .call_static_method(
            "javax/crypto/KeyGenerator",
            "getInstance",
            "(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/KeyGenerator;",
            &[JValue::Object(&alg), JValue::Object(&provider)],
        )
        .and_then(|v| v.l())
        .map_err(fail)?;
    env.call_method(
        &generator,
        "init",
        "(Ljava/security/spec/AlgorithmParameterSpec;)V",
        &[JValue::Object(&spec)],
    )
    .map_err(fail)?;
    env.call_method(&generator, "generateKey", "()Ljavax/crypto/SecretKey;", &[])
        .map_err(fail)?;
    Ok(())
}

fn secret_key<'a>(env: &mut JNIEnv<'a>) -> Result<JObject<'a>, PlatformError> {
    let ks = load_keystore(env)?;
    let alias = string(env, KEY_ALIAS)?;
    let has = env
        .call_method(
            &ks,
            "containsAlias",
            "(Ljava/lang/String;)Z",
            &[JValue::Object(&alias)],
        )
        .and_then(|v| v.z())
        .map_err(fail)?;
    if !has {
        create_key(env)?;
    }
    env.call_method(
        &ks,
        "getKey",
        "(Ljava/lang/String;[C)Ljava/security/Key;",
        &[JValue::Object(&alias), JValue::Object(&JObject::null())],
    )
    .and_then(|v| v.l())
    .map_err(fail)
}

fn cipher<'a>(env: &mut JNIEnv<'a>) -> Result<JObject<'a>, PlatformError> {
    let t = string(env, TRANSFORM)?;
    env.call_static_method(
        "javax/crypto/Cipher",
        "getInstance",
        "(Ljava/lang/String;)Ljavax/crypto/Cipher;",
        &[JValue::Object(&t)],
    )
    .and_then(|v| v.l())
    .map_err(fail)
}

fn do_final(env: &mut JNIEnv<'_>, c: &JObject<'_>, data: &[u8]) -> Result<Vec<u8>, PlatformError> {
    let input = env.byte_array_from_slice(data).map_err(fail)?;
    let out = env
        .call_method(c, "doFinal", "([B)[B", &[JValue::Object(&input)])
        .and_then(|v| v.l())
        .map_err(fail)?;
    env.convert_byte_array(JByteArray::from(out)).map_err(fail)
}

/// Encrypts `value` and writes it to `<files>/secrets/<name>.bin`.
pub fn set(name: &str, value: &str) -> Result<(), PlatformError> {
    let path = secret_path(name)?;
    let blob = with_context(|env, _| {
        let key = secret_key(env)?;
        let c = cipher(env)?;
        env.call_method(
            &c,
            "init",
            "(ILjava/security/Key;)V",
            &[JValue::Int(MODE_ENCRYPT), JValue::Object(&key)],
        )
        .map_err(fail)?;
        let iv = env
            .call_method(&c, "getIV", "()[B", &[])
            .and_then(|v| v.l())
            .map_err(fail)?;
        let mut blob = env.convert_byte_array(JByteArray::from(iv)).map_err(fail)?;
        blob.extend(do_final(env, &c, value.as_bytes())?);
        Ok(blob)
    })?;
    std::fs::write(path, blob).map_err(fail)
}

/// Reads and decrypts a secret; `None` when it was never stored.
pub fn get(name: &str) -> Result<Option<String>, PlatformError> {
    let path = secret_path(name)?;
    let Ok(blob) = std::fs::read(&path) else {
        return Ok(None);
    };
    let (iv, data) = blob.split_at(blob.len().min(12));
    let plain = with_context(|env, _| {
        let key = secret_key(env)?;
        let c = cipher(env)?;
        let iv_arr = env.byte_array_from_slice(iv).map_err(fail)?;
        let spec = env
            .new_object(
                "javax/crypto/spec/GCMParameterSpec",
                "(I[B)V",
                &[JValue::Int(GCM_TAG_BITS), JValue::Object(&iv_arr)],
            )
            .map_err(fail)?;
        env.call_method(
            &c,
            "init",
            "(ILjava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;)V",
            &[
                JValue::Int(MODE_DECRYPT),
                JValue::Object(&key),
                JValue::Object(&spec),
            ],
        )
        .map_err(fail)?;
        do_final(env, &c, data)
    })?;
    String::from_utf8(plain).map(Some).map_err(fail)
}

/// Removes a stored secret.
pub fn delete(name: &str) -> Result<(), PlatformError> {
    let path = secret_path(name)?;
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(fail(e)),
    }
}
