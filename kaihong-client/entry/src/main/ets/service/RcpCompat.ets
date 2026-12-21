import { http } from '@kit.NetworkKit'

export namespace rcp {
  export type HttpMethod = string

  interface TransferOptions {
    autoRedirect?: boolean
    timeout?: TimeoutOptions
  }
  interface TimeoutOptions {
    connectMs?: number
    transferMs?: number
  }
  interface TracingOptions {
    verbose?: boolean
    httpEventsHandler?: HttpEventsHandler
  }
  interface HttpEventsHandler {
    onDataReceive?: (buffer: ArrayBuffer) => number
  }
  export interface RequestOptions {
    transfer?: TransferOptions
    tracing?: TracingOptions
  }

  export class Request {
    url: string
    method: HttpMethod
    headers: Record<string, string>
    content?: string
    options?: RequestOptions
    constructor(url: string, method: HttpMethod, headers?: Record<string, string>, content?: string,
      _a?: Object, _b?: Object, options?: RequestOptions) {
      this.url = url
      this.method = method
      this.headers = headers ?? {}
      this.content = content
      this.options = options
    }
  }

  export interface Response {
    statusCode: number
    body?: ArrayBuffer
  }

  export class Session {
    private task?: http.HttpRequest
    private closed: boolean = false

    async fetch(request: Request): Promise<Response> {
      const task = http.createHttp()
      this.task = task
      const method: http.RequestMethod = request.method === 'POST' ? http.RequestMethod.POST :
        request.method === 'PUT' ? http.RequestMethod.PUT :
        request.method === 'DELETE' ? http.RequestMethod.DELETE :
        request.method === 'HEAD' ? http.RequestMethod.HEAD :
        request.method === 'OPTIONS' ? http.RequestMethod.OPTIONS : http.RequestMethod.GET
      const header: Record<string, string> = {}
      Object.keys(request.headers).forEach((key: string) => { header[key] = request.headers[key] })
      const response = await task.request(request.url, {
        method: method,
        header: header,
        extraData: request.content,
        connectTimeout: request.options?.transfer?.timeout?.connectMs ?? 10000,
        readTimeout: request.options?.transfer?.timeout?.transferMs ?? 15000,
        expectDataType: http.HttpDataType.ARRAY_BUFFER
      })
      const statusCode: number = response.responseCode as number
      let body: ArrayBuffer = new ArrayBuffer(0)
      if (response.result instanceof ArrayBuffer) {
        body = response.result as ArrayBuffer
      } else if (response.result !== undefined && response.result !== null) {
        const text: string = `${response.result}`
        body = utilTextEncode(text)
      }
      const handler = request.options?.tracing?.httpEventsHandler
      if (handler?.onDataReceive) {
        handler.onDataReceive(body)
      }
      return { statusCode: statusCode, body: body }
    }

    cancel(): void {
      if (this.task && !this.closed) {
        this.task.destroy()
      }
    }

    close(): void {
      this.closed = true
      if (this.task) {
        this.task.destroy()
      }
    }
  }

  export function createSession(): Session {
    return new Session()
  }
}

function utilTextEncode(text: string): ArrayBuffer {
  const bytes: Uint8Array = new Uint8Array(text.length)
  for (let i = 0; i < text.length; i++) {
    bytes[i] = text.charCodeAt(i) & 0xff
  }
  return bytes.buffer as ArrayBuffer
}
