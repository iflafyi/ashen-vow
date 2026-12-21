// localStorage bridge for the quad-storage crate. Falls back to memory when storage is blocked.
(function () {
    var mem = {};
    var ls = null;
    try { ls = window.localStorage; ls.setItem("__t", "1"); ls.removeItem("__t"); } catch (e) { ls = null; }
    var S = {
        length: function () { return ls ? ls.length : Object.keys(mem).length; },
        key: function (i) { return ls ? ls.key(i) : (Object.keys(mem)[i] || null); },
        get: function (k) { try { return ls ? ls.getItem(k) : (k in mem ? mem[k] : null); } catch (e) { return null; } },
        set: function (k, v) { mem[k] = v; try { if (ls) ls.setItem(k, v); } catch (e) {} },
        remove: function (k) { delete mem[k]; try { if (ls) ls.removeItem(k); } catch (e) {} },
        clear: function () { mem = {}; try { if (ls) ls.clear(); } catch (e) {} }
    };
    function register(importObject) {
        var env = importObject.env;
        env.quad_storage_length = function () { return S.length(); };
        env.quad_storage_has_key = function (i) { return +(S.key(i) != null); };
        env.quad_storage_key = function (i) { return js_object(S.key(i)); };
        env.quad_storage_has_value = function (key) { return +(S.get(get_js_object(key)) != null); };
        env.quad_storage_get = function (key) { return js_object(S.get(get_js_object(key))); };
        env.quad_storage_set = function (key, value) { S.set(get_js_object(key), get_js_object(value)); };
        env.quad_storage_remove = function (key) { S.remove(get_js_object(key)); };
        env.quad_storage_clear = function () { S.clear(); };
    }
    miniquad_add_plugin({ register_plugin: register, name: "quad_storage", version: 65536 });
})();
