"use strict";
SwaggerUIBundle({
  url: "/openapi.json",
  dom_id: "#swagger-ui",
  validatorUrl: null,
  queryConfigEnabled: false,
  persistAuthorization: false,
  deepLinking: true,
  filter: true,
  defaultModelsExpandDepth: -1,
  requestInterceptor(request) {
    if (new URL(request.url, location.href).origin !== location.origin) {
      throw new Error("Only this Troll server is available.");
    }
    request.redirect = "error";
    request.referrerPolicy = "same-origin";
    return request;
  },
});
