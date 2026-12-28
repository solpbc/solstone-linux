// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
//
// Minimal verified public C ABI declarations for WebKitGTK 6.0 (2.54.5),
// JavaScriptCoreGTK 6.0, and libsoup-3.0 when building standalone against
// solstone-linux's bundled shared libraries without the full SDK headers.
// Inside solstone-linux's SDK image, define SOLSTONE_HAVE_WEBKIT_HEADERS
// to include <webkit/webkit.h> directly.

#ifndef SOLSTONE_WEBKIT6_ABI_H
#define SOLSTONE_WEBKIT6_ABI_H

#ifdef SOLSTONE_HAVE_WEBKIT_HEADERS
#include <webkit/webkit.h>
#include <libsoup/soup.h>
#else
#include <gtk/gtk.h>
#include <gio/gio.h>

typedef struct _WebKitWebContext WebKitWebContext;
typedef struct _WebKitNetworkSession WebKitNetworkSession;
typedef struct _WebKitNetworkProxySettings WebKitNetworkProxySettings;
typedef struct _WebKitCookieManager WebKitCookieManager;
typedef struct _WebKitUserContentManager WebKitUserContentManager;
typedef struct _WebKitUserContentFilterStore WebKitUserContentFilterStore;
typedef struct _WebKitUserContentFilter WebKitUserContentFilter;
typedef struct _WebKitUserScript WebKitUserScript;
typedef struct _WebKitSettings WebKitSettings;
typedef struct _WebKitFeatureList WebKitFeatureList;
typedef struct _WebKitFeature WebKitFeature;
typedef struct _WebKitWebView WebKitWebView;
typedef struct _WebKitSecurityManager WebKitSecurityManager;
typedef struct _WebKitURISchemeRequest WebKitURISchemeRequest;
typedef struct _WebKitURISchemeResponse WebKitURISchemeResponse;
G_DEFINE_AUTOPTR_CLEANUP_FUNC(WebKitURISchemeResponse, g_object_unref)
typedef struct _WebKitPolicyDecision WebKitPolicyDecision;
typedef struct _WebKitNavigationPolicyDecision WebKitNavigationPolicyDecision;
typedef struct _WebKitResponsePolicyDecision WebKitResponsePolicyDecision;
typedef struct _WebKitNavigationAction WebKitNavigationAction;
typedef struct _WebKitURIRequest WebKitURIRequest;
typedef struct _WebKitURIResponse WebKitURIResponse;
typedef struct _WebKitDownload WebKitDownload;
typedef struct _WebKitPermissionRequest WebKitPermissionRequest;
typedef struct _WebKitScriptDialog WebKitScriptDialog;
typedef struct _WebKitScriptMessageReply WebKitScriptMessageReply;
typedef struct _WebKitNotification WebKitNotification;
typedef struct _WebKitPrintOperation WebKitPrintOperation;
typedef struct _WebKitFileChooserRequest WebKitFileChooserRequest;
typedef struct _WebKitInputMethodContext WebKitInputMethodContext;
typedef struct _JSCValue JSCValue;
typedef struct _JSCContext JSCContext;
typedef struct _SoupMessageHeaders SoupMessageHeaders;
typedef struct _SoupCookie SoupCookie;

typedef enum {
    WEBKIT_NETWORK_PROXY_MODE_DEFAULT = 0,
    WEBKIT_NETWORK_PROXY_MODE_NO_PROXY = 1,
    WEBKIT_NETWORK_PROXY_MODE_CUSTOM = 2,
} WebKitNetworkProxyMode;

typedef enum {
    WEBKIT_USER_CONTENT_INJECT_ALL_FRAMES = 0,
    WEBKIT_USER_CONTENT_INJECT_TOP_FRAME = 1,
} WebKitUserContentInjectedFrames;

typedef enum {
    WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START = 0,
    WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_END = 1,
} WebKitUserScriptInjectionTime;

typedef enum {
    WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION = 0,
    WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION = 1,
    WEBKIT_POLICY_DECISION_TYPE_RESPONSE = 2,
} WebKitPolicyDecisionType;

typedef enum {
    WEBKIT_LOAD_STARTED = 0,
    WEBKIT_LOAD_REDIRECTED = 1,
    WEBKIT_LOAD_COMMITTED = 2,
    WEBKIT_LOAD_FINISHED = 3,
} WebKitLoadEvent;

typedef enum {
    WEBKIT_COOKIE_POLICY_ACCEPT_ALWAYS = 0,
    WEBKIT_COOKIE_POLICY_ACCEPT_NEVER = 1,
    WEBKIT_COOKIE_POLICY_ACCEPT_NO_THIRD_PARTY = 2,
} WebKitCookieAcceptPolicy;

typedef enum {
    WEBKIT_TLS_ERRORS_POLICY_IGNORE = 0,
    WEBKIT_TLS_ERRORS_POLICY_FAIL = 1,
} WebKitTLSErrorsPolicy;

typedef enum {
    SOUP_MESSAGE_HEADERS_REQUEST = 0,
    SOUP_MESSAGE_HEADERS_RESPONSE = 1,
    SOUP_MESSAGE_HEADERS_MULTIPART = 2,
} SoupMessageHeadersType;

typedef void (*WebKitURISchemeRequestCallback)(WebKitURISchemeRequest *request, gpointer user_data);

guint webkit_get_major_version(void);
guint webkit_get_minor_version(void);
guint webkit_get_micro_version(void);

GType webkit_web_view_get_type(void);
#define WEBKIT_TYPE_WEB_VIEW (webkit_web_view_get_type())

WebKitWebContext *webkit_web_context_new(void);
WebKitSecurityManager *webkit_web_context_get_security_manager(WebKitWebContext *ctx);
void webkit_web_context_register_uri_scheme(WebKitWebContext *ctx, const char *scheme,
    WebKitURISchemeRequestCallback callback, gpointer user_data, GDestroyNotify destroy);

void webkit_security_manager_register_uri_scheme_as_secure(WebKitSecurityManager *mgr, const char *scheme);
void webkit_security_manager_register_uri_scheme_as_cors_enabled(WebKitSecurityManager *mgr, const char *scheme);
void webkit_security_manager_register_uri_scheme_as_display_isolated(WebKitSecurityManager *mgr, const char *scheme);

WebKitNetworkSession *webkit_network_session_new_ephemeral(void);
gboolean webkit_network_session_is_ephemeral(WebKitNetworkSession *session);
void webkit_network_session_set_proxy_settings(WebKitNetworkSession *session,
    WebKitNetworkProxyMode mode, WebKitNetworkProxySettings *settings);
void webkit_network_session_set_persistent_credential_storage_enabled(WebKitNetworkSession *session, gboolean enabled);
void webkit_network_session_set_tls_errors_policy(WebKitNetworkSession *session, WebKitTLSErrorsPolicy policy);
void webkit_network_session_allow_tls_certificate_for_host(WebKitNetworkSession *session,
    GTlsCertificate *cert, const char *host);
WebKitCookieManager *webkit_network_session_get_cookie_manager(WebKitNetworkSession *session);

WebKitNetworkProxySettings *webkit_network_proxy_settings_new(const char *default_proxy_uri,
    const char *const *ignore_hosts);
void webkit_network_proxy_settings_free(WebKitNetworkProxySettings *settings);

void webkit_cookie_manager_set_accept_policy(WebKitCookieManager *mgr, WebKitCookieAcceptPolicy policy);
void webkit_cookie_manager_add_cookie(WebKitCookieManager *mgr, SoupCookie *cookie,
    GCancellable *cancellable, GAsyncReadyCallback cb, gpointer user_data);
gboolean webkit_cookie_manager_add_cookie_finish(WebKitCookieManager *mgr, GAsyncResult *res, GError **err);
void webkit_cookie_manager_get_all_cookies(WebKitCookieManager *mgr,
    GCancellable *cancellable, GAsyncReadyCallback cb, gpointer user_data);
GList *webkit_cookie_manager_get_all_cookies_finish(WebKitCookieManager *mgr, GAsyncResult *res, GError **err);

SoupCookie *soup_cookie_new(const char *name, const char *value, const char *domain, const char *path, int max_age);
const char *soup_cookie_get_name(SoupCookie *cookie);
const char *soup_cookie_get_value(SoupCookie *cookie);
void soup_cookie_free(SoupCookie *cookie);

SoupMessageHeaders *soup_message_headers_new(SoupMessageHeadersType type);
void soup_message_headers_append(SoupMessageHeaders *hdrs, const char *name, const char *value);
void soup_message_headers_unref(SoupMessageHeaders *hdrs);

WebKitUserContentManager *webkit_user_content_manager_new(void);
void webkit_user_content_manager_add_script(WebKitUserContentManager *mgr, WebKitUserScript *script);
void webkit_user_content_manager_remove_all_scripts(WebKitUserContentManager *mgr);
void webkit_user_content_manager_add_filter(WebKitUserContentManager *mgr, WebKitUserContentFilter *filter);
void webkit_user_content_manager_remove_all_filters(WebKitUserContentManager *mgr);
gboolean webkit_user_content_manager_register_script_message_handler_with_reply(
    WebKitUserContentManager *mgr, const char *name, const char *world_name);
void webkit_user_content_manager_unregister_script_message_handler(
    WebKitUserContentManager *mgr, const char *name, const char *world_name);

WebKitUserScript *webkit_user_script_new(const char *source,
    WebKitUserContentInjectedFrames injected_frames, WebKitUserScriptInjectionTime injection_time,
    const char *const *allow_list, const char *const *block_list);
WebKitUserScript *webkit_user_script_new_for_world(const char *source,
    WebKitUserContentInjectedFrames injected_frames, WebKitUserScriptInjectionTime injection_time,
    const char *world_name, const char *const *allow_list, const char *const *block_list);
void webkit_user_script_unref(WebKitUserScript *script);

WebKitUserContentFilterStore *webkit_user_content_filter_store_new(const char *storage_path);
void webkit_user_content_filter_store_save(WebKitUserContentFilterStore *store, const char *id,
    GBytes *source, GCancellable *cancellable, GAsyncReadyCallback cb, gpointer user_data);
WebKitUserContentFilter *webkit_user_content_filter_store_save_finish(
    WebKitUserContentFilterStore *store, GAsyncResult *res, GError **err);
void webkit_user_content_filter_unref(WebKitUserContentFilter *filter);

WebKitSettings *webkit_settings_new(void);
WebKitFeatureList *webkit_settings_get_all_features(void);
gsize webkit_feature_list_get_length(WebKitFeatureList *list);
WebKitFeature *webkit_feature_list_get(WebKitFeatureList *list, gsize index);
void webkit_feature_list_unref(WebKitFeatureList *list);
const char *webkit_feature_get_identifier(WebKitFeature *feature);
gboolean webkit_settings_get_feature_enabled(WebKitSettings *settings, WebKitFeature *feature);
void webkit_settings_set_feature_enabled(WebKitSettings *settings, WebKitFeature *feature, gboolean enabled);

void webkit_settings_set_enable_webrtc(WebKitSettings *s, gboolean v);
void webkit_settings_set_enable_media_stream(WebKitSettings *s, gboolean v);
void webkit_settings_set_enable_dns_prefetching(WebKitSettings *s, gboolean v);
void webkit_settings_set_enable_hyperlink_auditing(WebKitSettings *s, gboolean v);
void webkit_settings_set_enable_html5_database(WebKitSettings *s, gboolean v);
void webkit_settings_set_enable_html5_local_storage(WebKitSettings *s, gboolean v);
void webkit_settings_set_enable_offline_web_application_cache(WebKitSettings *s, gboolean v);
void webkit_settings_set_enable_page_cache(WebKitSettings *s, gboolean v);
void webkit_settings_set_enable_developer_extras(WebKitSettings *s, gboolean v);
void webkit_settings_set_enable_encrypted_media(WebKitSettings *s, gboolean v);
void webkit_settings_set_enable_fullscreen(WebKitSettings *s, gboolean v);
void webkit_settings_set_enable_back_forward_navigation_gestures(WebKitSettings *s, gboolean v);
void webkit_settings_set_javascript_can_open_windows_automatically(WebKitSettings *s, gboolean v);
void webkit_settings_set_javascript_can_access_clipboard(WebKitSettings *s, gboolean v);
void webkit_settings_set_allow_modal_dialogs(WebKitSettings *s, gboolean v);
void webkit_settings_set_allow_file_access_from_file_urls(WebKitSettings *s, gboolean v);
void webkit_settings_set_allow_universal_access_from_file_urls(WebKitSettings *s, gboolean v);
void webkit_settings_set_allow_top_navigation_to_data_urls(WebKitSettings *s, gboolean v);
void webkit_settings_set_media_playback_requires_user_gesture(WebKitSettings *s, gboolean v);

void webkit_web_view_load_uri(WebKitWebView *view, const char *uri);
const char *webkit_web_view_get_uri(WebKitWebView *view);
void webkit_web_view_load_html(WebKitWebView *view, const char *html, const char *base_uri);
const char *webkit_web_view_get_title(WebKitWebView *view);
void webkit_web_view_stop_loading(WebKitWebView *view);
WebKitSettings *webkit_web_view_get_settings(WebKitWebView *view);
WebKitNetworkSession *webkit_web_view_get_network_session(WebKitWebView *view);
void webkit_web_view_set_input_method_context(WebKitWebView *view, WebKitInputMethodContext *ctx);
void webkit_web_view_evaluate_javascript(WebKitWebView *view, const char *script, gssize length,
    const char *world_name, const char *source_uri, GCancellable *cancellable,
    GAsyncReadyCallback cb, gpointer user_data);
JSCValue *webkit_web_view_evaluate_javascript_finish(WebKitWebView *view, GAsyncResult *res, GError **err);

const char *webkit_uri_scheme_request_get_uri(WebKitURISchemeRequest *req);
const char *webkit_uri_scheme_request_get_http_method(WebKitURISchemeRequest *req);
WebKitWebView *webkit_uri_scheme_request_get_web_view(WebKitURISchemeRequest *req);
void webkit_uri_scheme_request_finish_with_response(WebKitURISchemeRequest *req, WebKitURISchemeResponse *resp);
void webkit_uri_scheme_request_finish_error(WebKitURISchemeRequest *req, GError *err);

WebKitURISchemeResponse *webkit_uri_scheme_response_new(GInputStream *stream, gint64 stream_length);
void webkit_uri_scheme_response_set_status(WebKitURISchemeResponse *resp, guint status_code, const char *reason);
void webkit_uri_scheme_response_set_content_type(WebKitURISchemeResponse *resp, const char *content_type);
void webkit_uri_scheme_response_set_http_headers(WebKitURISchemeResponse *resp, SoupMessageHeaders *headers);

void webkit_policy_decision_use(WebKitPolicyDecision *dec);
void webkit_policy_decision_ignore(WebKitPolicyDecision *dec);
void webkit_policy_decision_download(WebKitPolicyDecision *dec);
WebKitNavigationAction *webkit_navigation_policy_decision_get_navigation_action(WebKitNavigationPolicyDecision *dec);
WebKitURIRequest *webkit_navigation_action_get_request(WebKitNavigationAction *action);
const char *webkit_uri_request_get_uri(WebKitURIRequest *req);
WebKitURIResponse *webkit_response_policy_decision_get_response(WebKitResponsePolicyDecision *dec);
gboolean webkit_response_policy_decision_is_main_frame_main_resource(WebKitResponsePolicyDecision *dec);
gboolean webkit_response_policy_decision_is_mime_type_supported(WebKitResponsePolicyDecision *dec);
const char *webkit_uri_response_get_uri(WebKitURIResponse *resp);
SoupMessageHeaders *webkit_uri_response_get_http_headers(WebKitURIResponse *resp);
const char *soup_message_headers_get_one(SoupMessageHeaders *hdrs, const char *name);

void webkit_download_cancel(WebKitDownload *dl);
void webkit_download_set_destination(WebKitDownload *dl, const char *path);
void webkit_permission_request_deny(WebKitPermissionRequest *req);
void webkit_script_dialog_close(WebKitScriptDialog *dialog);
void webkit_notification_close(WebKitNotification *notif);
void webkit_file_chooser_request_cancel(WebKitFileChooserRequest *req);
typedef struct _WebKitOptionMenu WebKitOptionMenu;
typedef struct _WebKitColorChooserRequest WebKitColorChooserRequest;
void webkit_option_menu_close(WebKitOptionMenu *menu);
void webkit_color_chooser_request_cancel(WebKitColorChooserRequest *request);

void webkit_script_message_reply_return_value(WebKitScriptMessageReply *reply, JSCValue *val);
void webkit_script_message_reply_return_error_message(WebKitScriptMessageReply *reply, const char *msg);
/* Boxed type, not a GObject. Park an async reply with these, not g_object_ref. */
WebKitScriptMessageReply *webkit_script_message_reply_ref(WebKitScriptMessageReply *reply);
void webkit_script_message_reply_unref(WebKitScriptMessageReply *reply);

char *jsc_value_to_string(JSCValue *val);
char *jsc_value_to_json(JSCValue *val, guint indent);
gboolean jsc_value_is_string(JSCValue *val);
JSCContext *jsc_value_get_context(JSCValue *val);
JSCValue *jsc_value_new_from_json(JSCContext *ctx, const char *json);
#endif
#endif
