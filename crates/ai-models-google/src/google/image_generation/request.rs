//! Google image generation request mapping.

use ai_interface::{
    ErrorKind, ImageGenerationAspect, ImageGenerationError, ImageGenerationRequest,
    ImageGenerationResult,
};
use ai_models_core::ErrorContext;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;

use crate::google::api::GeminiApi;

#[derive(Debug, Serialize)]
pub(super) struct GoogleImageRequest {
    contents: Vec<GoogleImageContent>,
    #[serde(rename = "generationConfig")]
    generation_config: GoogleImageGenerationConfig,
}

#[derive(Debug, Serialize)]
struct GoogleImageContent {
    role: &'static str,
    parts: Vec<GoogleImagePart>,
}

#[derive(Debug, Serialize)]
struct GoogleImagePart {
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(rename = "inlineData", skip_serializing_if = "Option::is_none")]
    inline_data: Option<GoogleInlineData>,
}

#[derive(Debug, Serialize)]
struct GoogleInlineData {
    #[serde(rename = "mimeType")]
    mime_type: String,
    data: String,
}

#[derive(Debug, Serialize)]
struct GoogleImageGenerationConfig {
    #[serde(rename = "responseModalities")]
    response_modalities: [&'static str; 1],
    #[serde(rename = "responseFormat", skip_serializing_if = "Option::is_none")]
    response_format: Option<ImageResponseFormat>,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ImageResponseFormat {
    Developer(GoogleResponseFormat),
    Vertex([GoogleResponseFormat; 1]),
}

#[derive(Debug, Serialize)]
struct GoogleResponseFormat {
    image: GoogleImageFormat,
}

#[derive(Debug, Serialize)]
struct GoogleImageFormat {
    #[serde(rename = "aspectRatio")]
    aspect_ratio: GoogleAspectRatio,
}

#[derive(Debug, Serialize)]
enum GoogleAspectRatio {
    #[serde(rename = "ASPECT_RATIO_ONE_BY_ONE")]
    OneByOne,
    #[serde(rename = "ASPECT_RATIO_THREE_BY_TWO")]
    ThreeByTwo,
    #[serde(rename = "ASPECT_RATIO_TWO_BY_THREE")]
    TwoByThree,
}

pub(super) fn build_request(
    context: &ErrorContext,
    api: GeminiApi,
    request: &ImageGenerationRequest,
) -> ImageGenerationResult<GoogleImageRequest> {
    if request.prompt.trim().is_empty() {
        return Err(ImageGenerationError::EmptyPrompt {
            core: Box::new(context.core(ErrorKind::InvalidRequest, "prompt must not be empty")),
        });
    }
    let mut parts = vec![GoogleImagePart {
        text: Some(request.prompt.clone()),
        inline_data: None,
    }];
    for image in &request.input_images {
        validate_media_type(context, &image.mime_type)?;
        parts.push(GoogleImagePart {
            text: None,
            inline_data: Some(GoogleInlineData {
                mime_type: image.mime_type.clone(),
                data: STANDARD.encode(&image.data),
            }),
        });
    }
    Ok(GoogleImageRequest {
        contents: vec![GoogleImageContent {
            role: "user",
            parts,
        }],
        generation_config: GoogleImageGenerationConfig {
            response_modalities: ["IMAGE"],
            response_format: map_aspect(request.aspect).map(|aspect_ratio| {
                let format = GoogleResponseFormat {
                    image: GoogleImageFormat { aspect_ratio },
                };
                match api {
                    GeminiApi::Developer => ImageResponseFormat::Developer(format),
                    GeminiApi::Vertex => ImageResponseFormat::Vertex([format]),
                }
            }),
        },
    })
}

fn validate_media_type(context: &ErrorContext, content_type: &str) -> ImageGenerationResult<()> {
    match content_type {
        "image/png" | "image/jpeg" | "image/webp" => Ok(()),
        _ => Err(ImageGenerationError::UnsupportedMediaType {
            core: Box::new(context.core(
                ErrorKind::UnsupportedInput,
                format!("unsupported media type `{content_type}`"),
            )),
            content_type: context.redact(content_type),
        }),
    }
}

fn map_aspect(aspect: ImageGenerationAspect) -> Option<GoogleAspectRatio> {
    match aspect {
        ImageGenerationAspect::Auto => None,
        ImageGenerationAspect::Square => Some(GoogleAspectRatio::OneByOne),
        ImageGenerationAspect::Landscape => Some(GoogleAspectRatio::ThreeByTwo),
        ImageGenerationAspect::Portrait => Some(GoogleAspectRatio::TwoByThree),
    }
}
