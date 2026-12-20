package dev.gpui.mobile;

import android.app.Activity;
import android.util.Log;

import androidx.annotation.NonNull;
import androidx.core.content.ContextCompat;
import androidx.credentials.Credential;
import androidx.credentials.CredentialManager;
import androidx.credentials.CredentialManagerCallback;
import androidx.credentials.CredentialOption;
import androidx.credentials.CustomCredential;
import androidx.credentials.GetCredentialRequest;
import androidx.credentials.GetCredentialResponse;
import androidx.credentials.exceptions.GetCredentialCancellationException;
import androidx.credentials.exceptions.GetCredentialException;
import androidx.credentials.exceptions.NoCredentialException;

import com.google.android.libraries.identity.googleid.GetGoogleIdOption;
import com.google.android.libraries.identity.googleid.GetSignInWithGoogleOption;
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential;
import com.google.android.libraries.identity.googleid.GoogleIdTokenParsingException;

public final class GoogleAuthBridge {

    private static final String TAG = "FamilionGoogleAuth";

    private GoogleAuthBridge() {
    }

    public static void signIn(@NonNull Activity activity, @NonNull String webClientId) {
        final String clientId = webClientId.trim();
        if (clientId.isEmpty()) {
            nativeOnGoogleSignInError("Google Web Client ID is missing.");
            return;
        }

        activity.runOnUiThread(() -> {
            if (activity.isFinishing() || activity.isDestroyed()) {
                nativeOnGoogleSignInCancelled();
                return;
            }
            launchCredentialRequest(activity, clientId, true);
        });
    }

    private static void launchCredentialRequest(
            @NonNull Activity activity,
            @NonNull String clientId,
            boolean tryGoogleIdFirst
    ) {
        try {
            CredentialManager credentialManager = CredentialManager.create(activity);
            CredentialOption option;
            if (tryGoogleIdFirst) {
                option = new GetGoogleIdOption.Builder()
                        .setFilterByAuthorizedAccounts(false)
                        .setServerClientId(clientId)
                        .setAutoSelectEnabled(false)
                        .build();
            } else {
                option = new GetSignInWithGoogleOption.Builder(clientId)
                        .build();
            }

            GetCredentialRequest request = new GetCredentialRequest.Builder()
                    .addCredentialOption(option)
                    .build();

            credentialManager.getCredentialAsync(
                    activity,
                    request,
                    null,
                    ContextCompat.getMainExecutor(activity),
                    new CredentialManagerCallback<GetCredentialResponse, GetCredentialException>() {
                        @Override
                        public void onResult(@NonNull GetCredentialResponse result) {
                            handleCredentialResult(result);
                        }

                        @Override
                        public void onError(@NonNull GetCredentialException error) {
                            handleCredentialError(activity, clientId, error, tryGoogleIdFirst);
                        }
                    }
            );
        } catch (Throwable error) {
            Log.e(TAG, "Failed to launch Google Credential Manager", error);
            if (tryGoogleIdFirst) {
                launchCredentialRequest(activity, clientId, false);
                return;
            }
            String message = error.getMessage();
            nativeOnGoogleSignInError(
                    message != null && !message.trim().isEmpty()
                            ? message
                            : "Failed to launch Google account picker."
            );
        }
    }

    private static void handleCredentialResult(@NonNull GetCredentialResponse result) {
        Credential credential = result.getCredential();
        if (credential instanceof CustomCredential
                && GoogleIdTokenCredential.TYPE_GOOGLE_ID_TOKEN_CREDENTIAL.equals(credential.getType())) {
            try {
                GoogleIdTokenCredential googleCredential =
                        GoogleIdTokenCredential.createFrom(credential.getData());
                String idToken = googleCredential.getIdToken();
                if (idToken == null || idToken.trim().isEmpty()) {
                    nativeOnGoogleSignInError("Google did not return an ID token.");
                } else {
                    nativeOnGoogleSignInSuccess(idToken);
                }
            } catch (Exception error) {
                if (error instanceof GoogleIdTokenParsingException) {
                    Log.e(TAG, "Invalid Google ID token credential", error);
                    nativeOnGoogleSignInError("Failed to parse Google ID token credential.");
                } else {
                    Log.e(TAG, "Failed to read Google credential", error);
                    String message = error.getMessage();
                    nativeOnGoogleSignInError(
                            message != null && !message.trim().isEmpty()
                                    ? message
                                    : "Failed to parse Google ID token credential."
                    );
                }
            }
        } else {
            nativeOnGoogleSignInError("Unexpected credential type returned by Google.");
        }
    }

    private static void handleCredentialError(
            @NonNull Activity activity,
            @NonNull String clientId,
            @NonNull GetCredentialException error,
            boolean allowSignInWithGoogleFallback
    ) {
        if (error instanceof GetCredentialCancellationException) {
            nativeOnGoogleSignInCancelled();
            return;
        }
        if (error instanceof NoCredentialException) {
            String message = error.getMessage();
            if (allowSignInWithGoogleFallback) {
                Log.w(
                        TAG,
                        "GetGoogleIdOption returned NoCredentialException ("
                                + message
                                + "); falling back to GetSignInWithGoogleOption"
                );
                launchCredentialRequest(activity, clientId, false);
                return;
            }
            Log.w(
                    TAG,
                    "Google Credential Manager returned NoCredentialException after GetSignInWithGoogleOption: "
                            + message,
                    error
            );
            nativeOnGoogleSignInNoAccount(
                    message != null && !message.trim().isEmpty()
                            ? message
                            : "No Google account found on this device."
            );
            return;
        }

        CharSequence errorMsg = error.getErrorMessage();
        String message = errorMsg != null ? errorMsg.toString() : error.getMessage();
        Log.e(TAG, "Google Credential Manager sign-in error: " + message, error);
        nativeOnGoogleSignInError(
                message != null && !message.trim().isEmpty()
                        ? message
                        : "Google Sign-In failed."
        );
    }

    public static native void nativeOnGoogleSignInSuccess(String idToken);

    public static native void nativeOnGoogleSignInCancelled();

    public static native void nativeOnGoogleSignInNoAccount(String message);

    public static native void nativeOnGoogleSignInError(String message);
}
