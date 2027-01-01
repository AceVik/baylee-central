/* @ts-self-types="./central_web_crypto.d.ts" */

/**
 * Chat cryptography retained only for the lifetime of the unlocked worker.
 */
export class Chat {
    static __wrap(ptr) {
        const obj = Object.create(Chat.prototype);
        obj.__wbg_ptr = ptr;
        ChatFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        ChatFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_chat_free(ptr, 0);
    }
    /**
     * Confirm exactly the public snapshot displayed to the person.
     *
     * # Errors
     * Unknown peers, malformed or stale confirmations.
     * @param {Uint8Array | number[]} keys
     */
    confirm(keys) {
        const ptr0 = passArray8ToWasm0(keys, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.chat_confirm(this.__wbg_ptr, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Stable public device fingerprint.
     * @returns {string}
     */
    get device() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.chat_device(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * The identity's secret bytes, for the Worker to seal at once under the
     * browser's non-extractable key and wipe; never for the page.
     * @returns {Uint8Array}
     */
    keep() {
        const ret = wasm.chat_keep(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * Validate a peer's keys and return its safety-number review as JSON.
     *
     * # Errors
     * Malformed, duplicated or substituted own-account keys.
     * @param {Uint8Array | number[]} keys
     * @returns {Uint8Array}
     */
    observe(keys) {
        const ptr0 = passArray8ToWasm0(keys, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.chat_observe(this.__wbg_ptr, ptr0, len0);
        if (ret[3]) {
            throw takeFromExternrefTable0(ret[2]);
        }
        var v2 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v2;
    }
    /**
     * Authenticate and open a delivery for display.
     *
     * # Errors
     * Malformed, forged, misaddressed or unconfirmed messages.
     * @param {Uint8Array | number[]} delivery
     * @returns {Uint8Array}
     */
    open(delivery) {
        const ptr0 = passArray8ToWasm0(delivery, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.chat_open(this.__wbg_ptr, ptr0, len0);
        if (ret[3]) {
            throw takeFromExternrefTable0(ret[2]);
        }
        var v2 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v2;
    }
    /**
     * Public signed registration as JSON bytes.
     *
     * # Errors
     * Invalid binding or encoding.
     * @returns {Uint8Array}
     */
    registration() {
        const ret = wasm.chat_registration(this.__wbg_ptr);
        if (ret[3]) {
            throw takeFromExternrefTable0(ret[2]);
        }
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * Restore an authenticated account-bound trust state before reading new keys.
     *
     * # Errors
     * Wrong account, corruption, duplicates or size overflow.
     * @param {Uint8Array | number[]} record
     */
    restore_trust(record) {
        const ptr0 = passArray8ToWasm0(record, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.chat_restore_trust(this.__wbg_ptr, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Authenticated ciphertext for the browser's peer-key trust state.
     *
     * # Errors
     * Randomness, encoding or encryption failure.
     * @returns {Uint8Array}
     */
    save_trust() {
        const ret = wasm.chat_save_trust(this.__wbg_ptr);
        if (ret[3]) {
            throw takeFromExternrefTable0(ret[2]);
        }
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * Seal one message with fresh randomness and a new correlation ID.
     *
     * # Errors
     * Invalid text/membership, changed keys or randomness failure.
     * @param {string} conv
     * @param {string} text
     * @param {boolean} emote
     * @param {Uint32Array | number[]} members
     * @param {bigint} now
     * @returns {Uint8Array}
     */
    seal(conv, text, emote, members, now) {
        const val4 = +emote;
        const val5 = BigInt.asIntN(64, now);
        let ptr0, len0, ptr1, len1, ptr2, len2;
        try {
            ptr0 = passStringToWasm0(conv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passStringToWasm0(text, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            len1 = WASM_VECTOR_LEN;
            ptr2 = passArray32ToWasm0(members, wasm.__wbindgen_malloc);
            len2 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr2) { wasm.__wbindgen_free(ptr2, len2 * 4, 4); }
            if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
            if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
            throw e;
        }
        const ret = wasm.chat_seal(this.__wbg_ptr, ptr0, len0, ptr1, len1, val4, ptr2, len2, val5);
        if (ret[3]) {
            throw takeFromExternrefTable0(ret[2]);
        }
        var v6 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v6;
    }
}
if (Symbol.dispose) Chat.prototype[Symbol.dispose] = Chat.prototype.free;

/**
 * A finished registration: what `EnrollmentFinish` sends, and the
 * recovery code to show once. Free it once read; that wipes the code.
 */
export class Enrolled {
    static __wrap(ptr) {
        const obj = Object.create(Enrolled.prototype);
        obj.__wbg_ptr = ptr;
        EnrolledFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        EnrolledFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_enrolled_free(ptr, 0);
    }
    /**
     * The initial account document, sealed.
     * @returns {Uint8Array}
     */
    get document() {
        const ret = wasm.enrolled_document(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * The OPAQUE registration upload.
     * @returns {Uint8Array}
     */
    get record() {
        const ret = wasm.enrolled_record(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * The master key under the recovery code (73 bytes).
     * @returns {Uint8Array}
     */
    get recovery() {
        const ret = wasm.enrolled_recovery(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * The recovery code's written form. Read from the wiped buffer rather
     * than handed over, so no copy stays behind in the module's memory.
     * @returns {string}
     */
    get recovery_code() {
        const ret = wasm.enrolled_recovery_code(this.__wbg_ptr);
        return ret;
    }
    /**
     * The master key under the password (73 bytes).
     * @returns {Uint8Array}
     */
    get wrapped_master() {
        const ret = wasm.enrolled_wrapped_master(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
}
if (Symbol.dispose) Enrolled.prototype[Symbol.dispose] = Enrolled.prototype.free;

/**
 * A registration under way. `message` is the OPAQUE registration request
 * for `EnrollmentStart`.
 */
export class Enrollment {
    static __wrap(ptr) {
        const obj = Object.create(Enrollment.prototype);
        obj.__wbg_ptr = ptr;
        EnrollmentFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        EnrollmentFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_enrollment_free(ptr, 0);
    }
    /**
     * The OPAQUE registration request.
     * @returns {Uint8Array}
     */
    get message() {
        const ret = wasm.enrollment_message(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
}
if (Symbol.dispose) Enrollment.prototype[Symbol.dispose] = Enrollment.prototype.free;

/**
 * A sign-in under way. `message` is KE1 for `LoginStart`.
 */
export class Login {
    static __wrap(ptr) {
        const obj = Object.create(Login.prototype);
        obj.__wbg_ptr = ptr;
        LoginFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        LoginFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_login_free(ptr, 0);
    }
    /**
     * KE1.
     * @returns {Uint8Array}
     */
    get message() {
        const ret = wasm.login_message(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
}
if (Symbol.dispose) Login.prototype[Symbol.dispose] = Login.prototype.free;

/**
 * A sign-in whose KE3 is ready: `message` goes to `LoginFinish`, and the
 * handle checks the master key that answer brings.
 */
export class LoginKey {
    static __wrap(ptr) {
        const obj = Object.create(LoginKey.prototype);
        obj.__wbg_ptr = ptr;
        LoginKeyFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        LoginKeyFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_loginkey_free(ptr, 0);
    }
    /**
     * KE3.
     * @returns {Uint8Array}
     */
    get message() {
        const ret = wasm.loginkey_message(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
}
if (Symbol.dispose) LoginKey.prototype[Symbol.dispose] = LoginKey.prototype.free;

/**
 * A finished pairing approval: what `PairApprove` sends.
 */
export class PairApproval {
    static __wrap(ptr) {
        const obj = Object.create(PairApproval.prototype);
        obj.__wbg_ptr = ptr;
        PairApprovalFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        PairApprovalFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_pairapproval_free(ptr, 0);
    }
    /**
     * The 32-byte approval proof under the account's key check.
     * @returns {Uint8Array}
     */
    get proof() {
        const ret = wasm.pairapproval_proof(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * The 80-byte HPKE-sealed master key.
     * @returns {Uint8Array}
     */
    get sealed() {
        const ret = wasm.pairapproval_sealed(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
}
if (Symbol.dispose) PairApproval.prototype[Symbol.dispose] = PairApproval.prototype.free;

/**
 * A pairing under way in the crypto Worker. Holds the master key and one-time
 * secret `S` until consumed by [`pair_approve`] or freed on cancel.
 */
export class Pairing {
    static __wrap(ptr) {
        const obj = Object.create(Pairing.prototype);
        obj.__wbg_ptr = ptr;
        PairingFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        PairingFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_pairing_free(ptr, 0);
    }
    /**
     * The account's 32-byte one-way key check (for `SetKeyCheck` if unset).
     * @returns {Uint8Array}
     */
    get key_check() {
        const ret = wasm.pairing_key_check(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * The 32-byte one-time secret `S` carried in `baylee://pair`.
     * @returns {Uint8Array}
     */
    get secret() {
        const ret = wasm.pairing_secret(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * Verify a client's pairing claim MAC under `S` and return the `XXX-XXX`
     * comparison code.
     *
     * # Errors
     *
     * `rejected` if the claim MAC does not verify or any field has the wrong
     * length.
     * @param {Uint8Array | number[]} handle
     * @param {Uint8Array | number[]} public_key
     * @param {Uint8Array | number[]} challenge
     * @param {Uint8Array | number[]} mac
     * @returns {string}
     */
    verify_claim(handle, public_key, challenge, mac) {
        let deferred6_0;
        let deferred6_1;
        try {
            let ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3;
            try {
                ptr0 = passArray8ToWasm0(handle, wasm.__wbindgen_malloc);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passArray8ToWasm0(public_key, wasm.__wbindgen_malloc);
                len1 = WASM_VECTOR_LEN;
                ptr2 = passArray8ToWasm0(challenge, wasm.__wbindgen_malloc);
                len2 = WASM_VECTOR_LEN;
                ptr3 = passArray8ToWasm0(mac, wasm.__wbindgen_malloc);
                len3 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr3) { wasm.__wbindgen_free(ptr3, len3 * 1, 1); }
                if (ptr2) { wasm.__wbindgen_free(ptr2, len2 * 1, 1); }
                if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
                if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
                throw e;
            }
            const ret = wasm.pairing_verify_claim(this.__wbg_ptr, ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3);
            var ptr5 = ret[0];
            var len5 = ret[1];
            if (ret[3]) {
                ptr5 = 0; len5 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred6_0 = ptr5;
            deferred6_1 = len5;
            return getStringFromWasm0(ptr5, len5);
        } finally {
            wasm.__wbindgen_free(deferred6_0, deferred6_1, 1);
        }
    }
}
if (Symbol.dispose) Pairing.prototype[Symbol.dispose] = Pairing.prototype.free;

/**
 * A password change under way: `login` is KE1 under the current password
 * and `registration` the OPAQUE registration request for the new one, both
 * for `ChangePasswordStart`.
 */
export class PasswordChange {
    static __wrap(ptr) {
        const obj = Object.create(PasswordChange.prototype);
        obj.__wbg_ptr = ptr;
        PasswordChangeFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        PasswordChangeFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_passwordchange_free(ptr, 0);
    }
    /**
     * KE1 under the current password.
     * @returns {Uint8Array}
     */
    get login() {
        const ret = wasm.passwordchange_login(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * The OPAQUE registration request for the new password.
     * @returns {Uint8Array}
     */
    get registration() {
        const ret = wasm.passwordchange_registration(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
}
if (Symbol.dispose) PasswordChange.prototype[Symbol.dispose] = PasswordChange.prototype.free;

/**
 * A password change, ready: what `ChangePasswordFinish` sends.
 */
export class PasswordChanged {
    static __wrap(ptr) {
        const obj = Object.create(PasswordChanged.prototype);
        obj.__wbg_ptr = ptr;
        PasswordChangedFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        PasswordChangedFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_passwordchanged_free(ptr, 0);
    }
    /**
     * KE3 under the current password.
     * @returns {Uint8Array}
     */
    get proof() {
        const ret = wasm.passwordchanged_proof(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * The OPAQUE registration upload for the new password.
     * @returns {Uint8Array}
     */
    get record() {
        const ret = wasm.passwordchanged_record(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * The same master key under the new password (73 bytes).
     * @returns {Uint8Array}
     */
    get wrapped_master() {
        const ret = wasm.passwordchanged_wrapped_master(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
}
if (Symbol.dispose) PasswordChanged.prototype[Symbol.dispose] = PasswordChanged.prototype.free;

/**
 * A recovery code made after a sign-in: what `SetRecovery` sends, and the
 * code to show once. Free it once read; that wipes the code.
 */
export class Recovered {
    static __wrap(ptr) {
        const obj = Object.create(Recovered.prototype);
        obj.__wbg_ptr = ptr;
        RecoveredFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        RecoveredFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_recovered_free(ptr, 0);
    }
    /**
     * The master key under the recovery code (73 bytes).
     * @returns {Uint8Array}
     */
    get recovery() {
        const ret = wasm.recovered_recovery(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * The recovery code's written form. Read from the wiped buffer rather
     * than handed over, so no copy stays behind in the module's memory.
     * @returns {string}
     */
    get recovery_code() {
        const ret = wasm.recovered_recovery_code(this.__wbg_ptr);
        return ret;
    }
}
if (Symbol.dispose) Recovered.prototype[Symbol.dispose] = Recovered.prototype.free;

/**
 * A reset under way. `message` is the OPAQUE registration request for
 * `ResetStart`.
 */
export class Reset {
    static __wrap(ptr) {
        const obj = Object.create(Reset.prototype);
        obj.__wbg_ptr = ptr;
        ResetFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        ResetFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_reset_free(ptr, 0);
    }
    /**
     * The OPAQUE registration request.
     * @returns {Uint8Array}
     */
    get message() {
        const ret = wasm.reset_message(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
}
if (Symbol.dispose) Reset.prototype[Symbol.dispose] = Reset.prototype.free;

/**
 * A reset that keeps the vault, ready: what `ResetFinish` sends with
 * `ResetVault::Keep`.
 */
export class ResetKept {
    static __wrap(ptr) {
        const obj = Object.create(ResetKept.prototype);
        obj.__wbg_ptr = ptr;
        ResetKeptFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        ResetKeptFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_resetkept_free(ptr, 0);
    }
    /**
     * The OPAQUE registration upload.
     * @returns {Uint8Array}
     */
    get record() {
        const ret = wasm.resetkept_record(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * The same master key under the new password (73 bytes).
     * @returns {Uint8Array}
     */
    get wrapped_master() {
        const ret = wasm.resetkept_wrapped_master(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
}
if (Symbol.dispose) ResetKept.prototype[Symbol.dispose] = ResetKept.prototype.free;

/**
 * A registration's proof of work under way: the challenge at its price
 * and the memory its evaluations work in. Free it when the last part is
 * found; that gives the memory back to the module before the password
 * stretch asks for its own.
 */
export class Work {
    static __wrap(ptr) {
        const obj = Object.create(Work.prototype);
        obj.__wbg_ptr = ptr;
        WorkFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WorkFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_work_free(ptr, 0);
    }
    /**
     * Looks for `part`'s counter among the `tries` counters from `from`
     * on: the first that solves the part, or nothing when none of them
     * does and the page asks again from `from + tries`.
     *
     * # Errors
     *
     * `rejected` for a part the challenge does not have.
     * @param {number} part
     * @param {bigint} from
     * @param {number} tries
     * @returns {bigint | undefined}
     */
    search(part, from, tries) {
        const ret = wasm.work_search(this.__wbg_ptr, part, from, tries);
        if (ret[3]) {
            throw takeFromExternrefTable0(ret[2]);
        }
        return ret[0] === 0 ? undefined : BigInt.asUintN(64, ret[1]);
    }
}
if (Symbol.dispose) Work.prototype[Symbol.dispose] = Work.prototype.free;

/**
 * The origin of the Central this module is bound to: the live one, unless the page
 * is staging's ([`from_page`]).
 * @returns {string}
 */
export function central_origin() {
    let deferred1_0;
    let deferred1_1;
    try {
        const ret = wasm.central_origin();
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
    } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
    }
}

/**
 * The chat identity again from the bytes [`Chat::keep`] gave, once the
 * Worker has opened them under the browser's key.
 *
 * # Errors
 * Rejects bytes of another length or an invalid public tag.
 * @param {Uint8Array | number[]} kept
 * @param {number} tag
 * @returns {Chat}
 */
export function chat_resume(kept, tag) {
    const val2 = +tag;
    const ptr0 = passArray8ToWasm0(kept, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.chat_resume(ptr0, len0, val2);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return Chat.__wrap(ret[0]);
}

/**
 * Consume an authenticated sign-in and derive the account's chat identity.
 *
 * # Errors
 * Rejects an invalid wrapper, identity or public tag.
 * @param {LoginKey} state
 * @param {Uint8Array | number[]} wrapped_master
 * @param {number} tag
 * @returns {Chat}
 */
export function chat_unlock(state, wrapped_master, tag) {
    const val3 = +tag;
    let ptr0, ptr1, len1;
    try {
        _assertClass(state, LoginKey);
        ptr0 = state.__destroy_into_raw();
        ptr1 = passArray8ToWasm0(wrapped_master, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) wasm.__wbg_loginkey_free(ptr0, 1);
        throw e;
    }
    const ret = wasm.chat_unlock(ptr0, ptr1, len1, val3);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return Chat.__wrap(ret[0]);
}

/**
 * Finish registering with `EnrollmentChallenge`'s message.
 *
 * # Errors
 *
 * `rejected` for a malformed response, `unavailable` without randomness.
 * @param {Enrollment} state
 * @param {Uint8Array | number[]} response
 * @returns {Enrolled}
 */
export function enrollment_finish(state, response) {
    let ptr0, ptr1, len1;
    try {
        _assertClass(state, Enrollment);
        ptr0 = state.__destroy_into_raw();
        ptr1 = passArray8ToWasm0(response, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) wasm.__wbg_enrollment_free(ptr0, 1);
        throw e;
    }
    const ret = wasm.enrollment_finish(ptr0, ptr1, len1);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return Enrolled.__wrap(ret[0]);
}

/**
 * Start registering: the `identity` of `Register`'s answer and the password.
 *
 * # Errors
 *
 * `rejected` for an empty or over-long password, an account that is not a
 * `UUIDv7` or epoch zero.
 * @param {string} password
 * @param {Uint8Array | number[]} account
 * @param {bigint} epoch
 * @returns {Enrollment}
 */
export function enrollment_start(password, account, epoch) {
    const val3 = BigInt.asIntN(64, epoch);
    let ptr0, len0, ptr1, len1;
    try {
        ptr0 = passStringToWasm0(password, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        len0 = WASM_VECTOR_LEN;
        ptr1 = passArray8ToWasm0(account, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
        throw e;
    }
    const ret = wasm.enrollment_start(ptr0, len0, ptr1, len1, val3);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return Enrollment.__wrap(ret[0]);
}

/**
 * Bind the module to the deployment whose website is at `origin`, the page's own
 * (`self.location.origin`): staging's for exactly staging's, live's for any other.
 * The worker calls it once before its first step; a second call changes nothing.
 * @param {string} origin
 */
export function from_page(origin) {
    const ptr0 = passStringToWasm0(origin, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    wasm.from_page(ptr0, len0);
}

/**
 * Check that `BrowserSession`'s `wrapped_master` opens, and keep nothing.
 *
 * # Errors
 *
 * `rejected` when it is malformed or does not open.
 * @param {LoginKey} state
 * @param {Uint8Array | number[]} wrapped_master
 */
export function login_confirm(state, wrapped_master) {
    let ptr0, ptr1, len1;
    try {
        _assertClass(state, LoginKey);
        ptr0 = state.__destroy_into_raw();
        ptr1 = passArray8ToWasm0(wrapped_master, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) wasm.__wbg_loginkey_free(ptr0, 1);
        throw e;
    }
    const ret = wasm.login_confirm(ptr0, ptr1, len1);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Answer `LoginChallenge`'s KE2. A wrong password is `rejected` here.
 *
 * # Errors
 *
 * `rejected` for a wrong password or a malformed or foreign response.
 * @param {Login} state
 * @param {Uint8Array | number[]} response
 * @returns {LoginKey}
 */
export function login_finish(state, response) {
    let ptr0, ptr1, len1;
    try {
        _assertClass(state, Login);
        ptr0 = state.__destroy_into_raw();
        ptr1 = passArray8ToWasm0(response, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) wasm.__wbg_login_free(ptr0, 1);
        throw e;
    }
    const ret = wasm.login_finish(ptr0, ptr1, len1);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return LoginKey.__wrap(ret[0]);
}

/**
 * Start signing in: `Discover`'s identity and the password.
 *
 * # Errors
 *
 * As [`enrollment_start`].
 * @param {string} password
 * @param {Uint8Array | number[]} account
 * @param {bigint} epoch
 * @returns {Login}
 */
export function login_start(password, account, epoch) {
    const val3 = BigInt.asIntN(64, epoch);
    let ptr0, len0, ptr1, len1;
    try {
        ptr0 = passStringToWasm0(password, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        len0 = WASM_VECTOR_LEN;
        ptr1 = passArray8ToWasm0(account, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
        throw e;
    }
    const ret = wasm.login_start(ptr0, len0, ptr1, len1, val3);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return Login.__wrap(ret[0]);
}

/**
 * Seal the master key to the claimed client's key and produce the approval
 * proof, consuming and wiping the pairing state.
 *
 * # Errors
 *
 * `rejected` for malformed inputs or an invalid client public key.
 * @param {Pairing} state
 * @param {Uint8Array | number[]} handle
 * @param {bigint} expires_at
 * @param {Uint8Array | number[]} public_key
 * @param {Uint8Array | number[]} challenge
 * @returns {PairApproval}
 */
export function pair_approve(state, handle, expires_at, public_key, challenge) {
    const val5 = BigInt.asIntN(64, expires_at);
    let ptr0, ptr1, len1, ptr2, len2, ptr3, len3;
    try {
        _assertClass(state, Pairing);
        ptr0 = state.__destroy_into_raw();
        ptr1 = passArray8ToWasm0(handle, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
        ptr2 = passArray8ToWasm0(public_key, wasm.__wbindgen_malloc);
        len2 = WASM_VECTOR_LEN;
        ptr3 = passArray8ToWasm0(challenge, wasm.__wbindgen_malloc);
        len3 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr3) { wasm.__wbindgen_free(ptr3, len3 * 1, 1); }
        if (ptr2) { wasm.__wbindgen_free(ptr2, len2 * 1, 1); }
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) wasm.__wbg_pairing_free(ptr0, 1);
        throw e;
    }
    const ret = wasm.pair_approve(ptr0, ptr1, len1, val5, ptr2, len2, ptr3, len3);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return PairApproval.__wrap(ret[0]);
}

/**
 * Unwrap `BrowserSession`'s `wrapped_master` inside the Worker to begin a
 * browser→client pairing.
 *
 * # Errors
 *
 * `rejected` if the wrapper is malformed or does not open; `unavailable`
 * without randomness.
 * @param {LoginKey} state
 * @param {Uint8Array | number[]} wrapped_master
 * @returns {Pairing}
 */
export function pair_unlock(state, wrapped_master) {
    let ptr0, ptr1, len1;
    try {
        _assertClass(state, LoginKey);
        ptr0 = state.__destroy_into_raw();
        ptr1 = passArray8ToWasm0(wrapped_master, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) wasm.__wbg_loginkey_free(ptr0, 1);
        throw e;
    }
    const ret = wasm.pair_unlock(ptr0, ptr1, len1);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return Pairing.__wrap(ret[0]);
}

/**
 * Finish a password change with `PasswordChallenge`'s KE2 and registration
 * response. A wrong current password is `rejected` here.
 *
 * # Errors
 *
 * `rejected` for a wrong current password and a malformed or foreign
 * challenge or response, `unavailable` without randomness.
 * @param {PasswordChange} state
 * @param {Uint8Array | number[]} challenge
 * @param {Uint8Array | number[]} registration
 * @returns {PasswordChanged}
 */
export function password_finish(state, challenge, registration) {
    let ptr0, ptr1, len1, ptr2, len2;
    try {
        _assertClass(state, PasswordChange);
        ptr0 = state.__destroy_into_raw();
        ptr1 = passArray8ToWasm0(challenge, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
        ptr2 = passArray8ToWasm0(registration, wasm.__wbindgen_malloc);
        len2 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr2) { wasm.__wbindgen_free(ptr2, len2 * 1, 1); }
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) wasm.__wbg_passwordchange_free(ptr0, 1);
        throw e;
    }
    const ret = wasm.password_finish(ptr0, ptr1, len1, ptr2, len2);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return PasswordChanged.__wrap(ret[0]);
}

/**
 * Start a password change after a sign-in in this Worker: the sign-in's
 * state opens `BrowserSession`'s `wrapped_master`, and the change proves
 * `current` afresh and registers `new`.
 *
 * # Errors
 *
 * `rejected` for a new password shorter than eight characters or
 * over-long, and a wrapper that is malformed or does not open.
 * @param {LoginKey} state
 * @param {Uint8Array | number[]} wrapped_master
 * @param {string} current
 * @param {string} _new
 * @returns {PasswordChange}
 */
export function password_start(state, wrapped_master, current, _new) {
    let ptr0, ptr1, len1, ptr2, len2, ptr3, len3;
    try {
        _assertClass(state, LoginKey);
        ptr0 = state.__destroy_into_raw();
        ptr1 = passArray8ToWasm0(wrapped_master, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
        ptr2 = passStringToWasm0(current, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        len2 = WASM_VECTOR_LEN;
        ptr3 = passStringToWasm0(_new, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        len3 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr3) { wasm.__wbindgen_free(ptr3, len3 * 1, 1); }
        if (ptr2) { wasm.__wbindgen_free(ptr2, len2 * 1, 1); }
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) wasm.__wbg_loginkey_free(ptr0, 1);
        throw e;
    }
    const ret = wasm.password_start(ptr0, ptr1, len1, ptr2, len2, ptr3, len3);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return PasswordChange.__wrap(ret[0]);
}

/**
 * In place of [`login_confirm`], for an account without a recovery code:
 * open `BrowserSession`'s `wrapped_master` and wrap the same master key
 * under a new recovery code, keeping no key.
 *
 * # Errors
 *
 * `rejected` when the wrapper is malformed or does not open, `unavailable`
 * without randomness.
 * @param {LoginKey} state
 * @param {Uint8Array | number[]} wrapped_master
 * @returns {Recovered}
 */
export function recovery_create(state, wrapped_master) {
    let ptr0, ptr1, len1;
    try {
        _assertClass(state, LoginKey);
        ptr0 = state.__destroy_into_raw();
        ptr1 = passArray8ToWasm0(wrapped_master, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) wasm.__wbg_loginkey_free(ptr0, 1);
        throw e;
    }
    const ret = wasm.recovery_create(ptr0, ptr1, len1);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return Recovered.__wrap(ret[0]);
}

/**
 * Finish a reset that keeps the vault with `ResetChallenge`'s registration
 * response and recovery wrapper. A recovery code that does not open the
 * wrapper is `rejected` here, before the reset code is spent.
 *
 * # Errors
 *
 * `rejected` for a reset started without a recovery code, a wrapper that
 * is malformed or does not open and a malformed response, `unavailable`
 * without randomness.
 * @param {Reset} state
 * @param {Uint8Array | number[]} response
 * @param {Uint8Array | number[]} recovery
 * @returns {ResetKept}
 */
export function reset_keep(state, response, recovery) {
    let ptr0, ptr1, len1, ptr2, len2;
    try {
        _assertClass(state, Reset);
        ptr0 = state.__destroy_into_raw();
        ptr1 = passArray8ToWasm0(response, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
        ptr2 = passArray8ToWasm0(recovery, wasm.__wbindgen_malloc);
        len2 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr2) { wasm.__wbindgen_free(ptr2, len2 * 1, 1); }
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) wasm.__wbg_reset_free(ptr0, 1);
        throw e;
    }
    const ret = wasm.reset_keep(ptr0, ptr1, len1, ptr2, len2);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return ResetKept.__wrap(ret[0]);
}

/**
 * Finish a reset that makes a new vault with `ResetChallenge`'s
 * registration response: what a registration makes, at the next epoch,
 * with the new recovery code to show once. Free it once read.
 *
 * # Errors
 *
 * `rejected` for a reset started with a recovery code and a malformed
 * response, `unavailable` without randomness.
 * @param {Reset} state
 * @param {Uint8Array | number[]} response
 * @returns {Enrolled}
 */
export function reset_new(state, response) {
    let ptr0, ptr1, len1;
    try {
        _assertClass(state, Reset);
        ptr0 = state.__destroy_into_raw();
        ptr1 = passArray8ToWasm0(response, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) wasm.__wbg_reset_free(ptr0, 1);
        throw e;
    }
    const ret = wasm.reset_new(ptr0, ptr1, len1);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return Enrolled.__wrap(ret[0]);
}

/**
 * Start a reset: `Discover`'s identity, the new password, and the recovery
 * code when the vault is kept. Without a recovery code a new vault is made,
 * at the next epoch.
 *
 * # Errors
 *
 * `rejected` for a password shorter than eight characters or over-long, an
 * account that is not a `UUIDv7`, epoch zero and a recovery code that does
 * not read as one.
 * @param {string} password
 * @param {Uint8Array | number[]} account
 * @param {bigint} epoch
 * @param {string | null} [recovery_code]
 * @returns {Reset}
 */
export function reset_start(password, account, epoch, recovery_code) {
    const val4 = BigInt.asIntN(64, epoch);
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
        ptr0 = passStringToWasm0(password, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        len0 = WASM_VECTOR_LEN;
        ptr1 = passArray8ToWasm0(account, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
        ptr2 = isLikeNone(recovery_code) ? 0 : passStringToWasm0(recovery_code, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        len2 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr2) { wasm.__wbindgen_free(ptr2, len2 * 1, 1); }
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
        if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
        throw e;
    }
    const ret = wasm.reset_start(ptr0, len0, ptr1, len1, val4, ptr2, len2);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return Reset.__wrap(ret[0]);
}

/**
 * Start on `Response::RegisterWork`'s challenge.
 *
 * # Errors
 *
 * `rejected` for a nonce of another shape or a price above the ceilings.
 * @param {string} nonce
 * @param {number} memory
 * @param {number} passes
 * @param {number} parts
 * @param {number} difficulty
 * @returns {Work}
 */
export function work_start(nonce, memory, passes, parts, difficulty) {
    const val2 = +memory;
    const val3 = +passes;
    const val4 = +parts;
    const val5 = +difficulty;
    const ptr0 = passStringToWasm0(nonce, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.work_start(ptr0, len0, val2, val3, val4, val5);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return Work.__wrap(ret[0]);
}
function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbg_Error_562e9416b3d784fb: function(arg0, arg1) {
            const ret = Error(getStringFromWasm0(arg0, arg1));
            return ret;
        },
        __wbg___wbindgen_is_function_4c000aa02c8b9599: function(arg0) {
            const ret = typeof(arg0) === 'function';
            return ret;
        },
        __wbg___wbindgen_is_object_4d0b3e7add4a4675: function(arg0) {
            const val = arg0;
            const ret = typeof(val) === 'object' && val !== null;
            return ret;
        },
        __wbg___wbindgen_is_string_025f5a7e962c86ed: function(arg0) {
            const ret = typeof(arg0) === 'string';
            return ret;
        },
        __wbg___wbindgen_is_undefined_d7900680c4b516fa: function(arg0) {
            const ret = arg0 === undefined;
            return ret;
        },
        __wbg___wbindgen_throw_a69a1cfc42edeaa0: function(arg0, arg1) {
            throw new Error(getStringFromWasm0(arg0, arg1));
        },
        __wbg_call_a3262fb19e5defc3: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.call(arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_crypto_23f565a907d30078: function(arg0) {
            const ret = arg0.crypto;
            return ret;
        },
        __wbg_getRandomValues_2dd18d196cda08aa: function() { return handleError(function (arg0, arg1) {
            globalThis.crypto.getRandomValues(getArrayU8FromWasm0(arg0, arg1));
        }, arguments); },
        __wbg_getRandomValues_d2908e0b99612b91: function() { return handleError(function (arg0, arg1) {
            arg0.getRandomValues(arg1);
        }, arguments); },
        __wbg_length_f910e4387e9c59ad: function(arg0) {
            const ret = arg0.length;
            return ret;
        },
        __wbg_msCrypto_d5f06fad6bf1409b: function(arg0) {
            const ret = arg0.msCrypto;
            return ret;
        },
        __wbg_new_with_length_86004102e0edb254: function(arg0) {
            const ret = new Uint8Array(arg0 >>> 0);
            return ret;
        },
        __wbg_node_86166ff8ce1f2002: function(arg0) {
            const ret = arg0.node;
            return ret;
        },
        __wbg_process_91f425a63f58e399: function(arg0) {
            const ret = arg0.process;
            return ret;
        },
        __wbg_prototypesetcall_bbd428f999d16198: function(arg0, arg1, arg2) {
            Uint8Array.prototype.set.call(getArrayU8FromWasm0(arg0, arg1), arg2);
        },
        __wbg_randomFillSync_34b023059e3363de: function() { return handleError(function (arg0, arg1) {
            arg0.randomFillSync(arg1);
        }, arguments); },
        __wbg_require_9a7d8cc2e1d275c0: function() { return handleError(function () {
            const ret = module.require;
            return ret;
        }, arguments); },
        __wbg_static_accessor_GLOBAL_5b59c807dad946c8: function() {
            const ret = typeof global === 'undefined' ? undefined : global;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_static_accessor_GLOBAL_THIS_50347cf7bb427660: function() {
            const ret = typeof globalThis === 'undefined' ? undefined : globalThis;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_static_accessor_SELF_88fdba72e177fcf4: function() {
            const ret = typeof self === 'undefined' ? undefined : self;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_static_accessor_WINDOW_7cd050778d82f47e: function() {
            const ret = typeof window === 'undefined' ? undefined : window;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_subarray_86403787b8830092: function(arg0, arg1, arg2) {
            const ret = arg0.subarray(arg1 >>> 0, arg2 >>> 0);
            return ret;
        },
        __wbg_versions_6e128a981b0df859: function(arg0) {
            const ret = arg0.versions;
            return ret;
        },
        __wbindgen_generic_0000000000000001: function(arg0, arg1) {
            // Cast intrinsic for `Ref(Slice(U8)) -> NamedExternref("Uint8Array")`.
            const ret = getArrayU8FromWasm0(arg0, arg1);
            return ret;
        },
        __wbindgen_generic_0000000000000002: function(arg0, arg1) {
            // Cast intrinsic for `Ref(String) -> Externref`.
            const ret = getStringFromWasm0(arg0, arg1);
            return ret;
        },
        __wbindgen_init_externref_table: function() {
            const table = wasm.__wbindgen_externrefs;
            table.set(0, undefined);
            table.set(1024, undefined);
            table.set(1025, null);
            table.set(1026, true);
            table.set(1027, false);
        },
    };
    return {
        __proto__: null,
        "./central_web_crypto_bg.js": import0,
    };
}

const ChatFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_chat_free(ptr, 1));
const EnrolledFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_enrolled_free(ptr, 1));
const EnrollmentFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_enrollment_free(ptr, 1));
const LoginFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_login_free(ptr, 1));
const LoginKeyFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_loginkey_free(ptr, 1));
const PairApprovalFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_pairapproval_free(ptr, 1));
const PairingFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_pairing_free(ptr, 1));
const PasswordChangeFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_passwordchange_free(ptr, 1));
const PasswordChangedFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_passwordchanged_free(ptr, 1));
const RecoveredFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_recovered_free(ptr, 1));
const ResetFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_reset_free(ptr, 1));
const ResetKeptFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_resetkept_free(ptr, 1));
const WorkFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_work_free(ptr, 1));

function addToExternrefTable0(obj) {
    const idx = wasm.__externref_table_alloc();
    wasm.__wbindgen_externrefs.set(idx, obj);
    return idx;
}

function _assertClass(instance, klass) {
    if (!(instance instanceof klass)) {
        throw new Error(`expected instance of ${klass.name}`);
    }
}

function getArrayU8FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);
}

function getStringFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    if (len <= 12) {
        const mem = getUint8ArrayMemory0();
        const end = ptr + len;
        let str = '';
        let i = ptr;
        for (; i + 4 <= end; i += 4) {
            const a = mem[i], b = mem[i + 1], c = mem[i + 2], d = mem[i + 3];
            if ((a | b | c | d) > 0x7F) break;
            str += String.fromCharCode(a, b, c, d);
        }
        for (; i < end; i++) {
            if (mem[i] > 0x7F) break;
            str += String.fromCharCode(mem[i]);
        }
        if (i === end) return str;
    }
    return decodeText(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

let cachedUint32ArrayMemory0 = null;
function getUint32ArrayMemory0() {
    if (cachedUint32ArrayMemory0 === null || cachedUint32ArrayMemory0.byteLength === 0) {
        cachedUint32ArrayMemory0 = new Uint32Array(wasm.memory.buffer);
    }
    return cachedUint32ArrayMemory0;
}

let cachedUint8ArrayMemory0 = null;
function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function handleError(f, args) {
    try {
        return f.apply(this, args);
    } catch (e) {
        const idx = addToExternrefTable0(e);
        wasm.__wbindgen_exn_store(idx);
        return null;
    }
}

function isLikeNone(x) {
    return x === undefined || x === null;
}

function passArray32ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 4, 4) >>> 0;
    getUint32ArrayMemory0().set(arg, ptr / 4);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
}

function passArray8ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 1, 1) >>> 0;
    getUint8ArrayMemory0().set(arg, ptr / 1);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
}

function passStringToWasm0(arg, malloc, realloc) {
    if (realloc === undefined) {
        const buf = cachedTextEncoder.encode(arg);
        const ptr = malloc(buf.length, 1) >>> 0;
        getUint8ArrayMemory0().subarray(ptr, ptr + buf.length).set(buf);
        WASM_VECTOR_LEN = buf.length;
        return ptr;
    }

    let len = arg.length;
    let ptr = malloc(len, 1) >>> 0;

    const mem = getUint8ArrayMemory0();

    let offset = 0;

    for (; offset < len; offset++) {
        const code = arg.charCodeAt(offset);
        if (code > 0x7F) break;
        mem[ptr + offset] = code;
    }
    if (offset !== len) {
        if (offset !== 0) {
            arg = arg.slice(offset);
        }
        ptr = realloc(ptr, len, len = offset + arg.length * 3, 1) >>> 0;
        const view = getUint8ArrayMemory0().subarray(ptr + offset, ptr + len);
        const ret = cachedTextEncoder.encodeInto(arg, view);

        offset += ret.written;
        ptr = realloc(ptr, len, offset, 1) >>> 0;
    }

    WASM_VECTOR_LEN = offset;
    return ptr;
}

function takeFromExternrefTable0(idx) {
    const value = wasm.__wbindgen_externrefs.get(idx);
    wasm.__externref_table_dealloc(idx);
    return value;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
cachedTextDecoder.decode();
const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(bytes) {
    numBytesDecoded += bytes.length;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
        cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
        cachedTextDecoder.decode();
        numBytesDecoded = bytes.length;
    }
    return cachedTextDecoder.decode(bytes);
}

const cachedTextEncoder = new TextEncoder();

if (!('encodeInto' in cachedTextEncoder)) {
    cachedTextEncoder.encodeInto = function (arg, view) {
        const buf = cachedTextEncoder.encode(arg);
        view.set(buf);
        return {
            read: arg.length,
            written: buf.length
        };
    };
}

let WASM_VECTOR_LEN = 0;

let wasmModule, wasmInstance, wasm;
function __wbg_finalize_init(instance, module) {
    wasmInstance = instance;
    wasm = instance.exports;
    wasmModule = module;
    cachedUint32ArrayMemory0 = null;
    cachedUint8ArrayMemory0 = null;
    wasm.__wbindgen_start();
    return wasm;
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (!module.ok) {
            throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);
        }

        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);
            } catch (e) {
                const validResponse = expectedResponseType(module.type);

                if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else { throw e; }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);
    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };
        } else {
            return instance;
        }
    }

    function expectedResponseType(type) {
        switch (type) {
            case 'basic': case 'cors': case 'default': return true;
        }
        return false;
    }
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (module !== undefined) {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();
    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }
    const instance = new WebAssembly.Instance(module, imports);
    return __wbg_finalize_init(instance, module);
}

let __wbg_init_promise;
async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;
    if (__wbg_init_promise === undefined) {
        __wbg_init_promise = __wbg_init_once(module_or_path);
        __wbg_init_promise.catch(() => { __wbg_init_promise = undefined; });
    }
    return __wbg_init_promise;
}

async function __wbg_init_once(module_or_path) {

    if (module_or_path !== undefined) {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (module_or_path === undefined) {
        module_or_path = new URL('central_web_crypto_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync, __wbg_init as default };
